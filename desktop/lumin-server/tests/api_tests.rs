use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use lumin_server::auth::AuthService;
use lumin_server::server::{build_router, AppState};
use lumin_server::settings::{Settings, SettingsService};
use serde_json::Value;
use tower::ServiceExt;

struct TestApp {
    router: Router,
    settings: Arc<SettingsService>,
    _dir: tempfile::TempDir,
}

struct Resp {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }

    fn header(&self, name: &str) -> String {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string()
    }
}

impl TestApp {
    fn new(mutator: impl FnOnce(&mut Settings)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config").join("settings.json");
        let settings = Arc::new(SettingsService::new(Some(config)));
        settings.load();

        let mut value = Settings::default();
        value.storage_root = dir.path().join("storage").to_string_lossy().to_string();
        mutator(&mut value);
        settings.save(&value).unwrap();

        let auth = Arc::new(AuthService::new(
            Some(dir.path().join("config").join("auth.json")),
            30,
        ));
        let router = build_router(AppState::new(settings.clone(), auth.clone()));

        Self {
            router,
            settings,
            _dir: dir,
        }
    }

    fn public_root(&self) -> PathBuf {
        self.settings.current().public_root_path()
    }

    fn write_file(&self, relative: &str, content: &[u8]) {
        let path = self
            .public_root()
            .join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    async fn send(&self, request: Request<Body>) -> Resp {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        Resp {
            status,
            headers,
            body: body.to_vec(),
        }
    }

    async fn get(&self, uri: &str) -> Resp {
        self.send(build_request(Method::GET, uri, None, None, None, None, false, &[]))
            .await
    }

    async fn get_as(&self, uri: &str, cookie: &str, csrf: &str) -> Resp {
        self.send(build_request(
            Method::GET,
            uri,
            None,
            Some(cookie),
            Some(csrf),
            None,
            false,
            &[],
        ))
        .await
    }

    async fn post_json(&self, uri: &str, body: &str, cookie: &str, csrf: &str, loopback: bool) -> Resp {
        self.send(build_request(
            Method::POST,
            uri,
            Some(body.as_bytes().to_vec()),
            if cookie.is_empty() { None } else { Some(cookie) },
            if csrf.is_empty() { None } else { Some(csrf) },
            Some("application/json"),
            loopback,
            &[],
        ))
        .await
    }

    async fn post_multipart(&self, uri: &str, body: Vec<u8>, boundary: &str, cookie: &str, csrf: &str) -> Resp {
        self.send(build_request(
            Method::POST,
            uri,
            Some(body),
            if cookie.is_empty() { None } else { Some(cookie) },
            if csrf.is_empty() { None } else { Some(csrf) },
            Some(&format!("multipart/form-data; boundary={boundary}")),
            false,
            &[],
        ))
        .await
    }

    /// 完成初始化并登录，返回 (Cookie, CSRF)。
    async fn setup_and_login(&self) -> (String, String) {
        let setup = self
            .post_json("/api/auth/setup", r#"{"password":"password123"}"#, "", "", true)
            .await;
        assert_eq!(StatusCode::OK, setup.status, "setup: {}", setup.text());

        let login = self
            .post_json(
                "/api/auth/login",
                r#"{"password":"password123"}"#,
                "",
                "",
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, login.status, "login: {}", login.text());

        let cookie = login
            .header("set-cookie")
            .split(';')
            .next()
            .unwrap_or("")
            .to_string();
        let csrf = login.json()["csrf"].as_str().unwrap_or("").to_string();
        (cookie, csrf)
    }
}

fn build_request(
    method: Method,
    uri: &str,
    body: Option<Vec<u8>>,
    cookie: Option<&str>,
    csrf: Option<&str>,
    content_type: Option<&str>,
    loopback: bool,
    extra: &[(&str, &str)],
) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(content_type) = content_type {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    if let Some(csrf) = csrf {
        builder = builder.header("X-LG-CSRF", csrf);
    }
    for (name, value) in extra {
        builder = builder.header(*name, *value);
    }

    let mut request = builder.body(Body::from(body.unwrap_or_default())).unwrap();
    if loopback {
        request.extensions_mut().insert(ConnectInfo(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            50000,
        )));
    }
    request
}

fn encode(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn multipart_body(boundary: &str, path: &str, file_name: &str, content: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"path\"\r\n\r\n{path}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[test]
fn health_and_static_pages() {
    runtime(async {
        let app = TestApp::new(|_| {});

        let health = app.get("/api/system/health").await;
        assert_eq!(StatusCode::OK, health.status);
        assert_eq!("ok", health.json()["status"]);
        assert!(health.header("content-type").contains("application/json"));

        let index = app.get("/").await;
        assert_eq!(StatusCode::OK, index.status);
        assert!(index.header("content-type").contains("text/html"));
        assert!(index.text().contains("萤火虫"), "首页应含中文品牌名");

        let script = app.get("/app.js").await;
        assert_eq!(StatusCode::OK, script.status);
        assert!(script.text().contains("/api/files"));
    });
}

#[test]
fn system_info_reports_settings() {
    runtime(async {
        let app = TestApp::new(|_| {});
        app.write_file("上传/a.txt", b"hello");

        let info = app.get("/api/system/info").await;
        assert_eq!(StatusCode::OK, info.status);

        let json = info.json();
        assert_eq!("Lumin", json["siteName"]);
        assert_eq!(true, json["anonymousUpload"]);
        assert_eq!(true, json["requiresSetup"]);
        assert!(json["usedBytes"].as_i64().unwrap() > 0);
        assert!(json["lanUrls"].is_array());
        assert_eq!(
            format!("http://127.0.0.1:{}", app.settings.current().port),
            json["localUrl"]
        );
    });
}

#[test]
fn auth_flow_setup_login_me_logout() {
    runtime(async {
        let app = TestApp::new(|_| {});

        let setup = app
            .post_json("/api/auth/setup", r#"{"password":"password123"}"#, "", "", true)
            .await;
        assert_eq!(StatusCode::OK, setup.status);

        let repeated = app
            .post_json("/api/auth/setup", r#"{"password":"password123"}"#, "", "", true)
            .await;
        assert_eq!(StatusCode::CONFLICT, repeated.status);

        let me = app.get("/api/auth/me").await;
        assert_eq!(true, me.json()["configured"]);
        assert_eq!(false, me.json()["authenticated"]);

        let wrong = app
            .post_json("/api/auth/login", r#"{"password":"nope"}"#, "", "", false)
            .await;
        assert_eq!(StatusCode::UNAUTHORIZED, wrong.status);

        let login = app
            .post_json(
                "/api/auth/login",
                r#"{"password":"password123"}"#,
                "",
                "",
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, login.status);
        assert!(login.header("set-cookie").contains("lg_session="));

        let cookie = login.header("set-cookie").split(';').next().unwrap().to_string();
        let csrf = login.json()["csrf"].as_str().unwrap().to_string();

        let me = app.send(build_request(
            Method::GET,
            "/api/auth/me",
            None,
            Some(&cookie),
            None,
            None,
            false,
            &[],
        ))
        .await;
        assert_eq!(true, me.json()["authenticated"]);
        assert_eq!(csrf, me.json()["csrf"].as_str().unwrap());

        let logout = app
            .post_json("/api/auth/logout", "", &cookie, &csrf, false)
            .await;
        assert_eq!(StatusCode::OK, logout.status);

        let me = app.send(build_request(
            Method::GET,
            "/api/auth/me",
            None,
            Some(&cookie),
            None,
            None,
            false,
            &[],
        ))
        .await;
        assert_eq!(false, me.json()["authenticated"]);
    });
}

#[test]
fn setup_requires_loopback_and_valid_password() {
    runtime(async {
        let app = TestApp::new(|_| {});

        let remote = app
            .post_json("/api/auth/setup", r#"{"password":"password123"}"#, "", "", false)
            .await;
        assert_eq!(StatusCode::FORBIDDEN, remote.status);

        let short = app
            .post_json("/api/auth/setup", r#"{"password":"short"}"#, "", "", true)
            .await;
        assert_eq!(StatusCode::BAD_REQUEST, short.status);

        let long = "a".repeat(129);
        let long_body = format!(r#"{{"password":"{long}"}}"#);
        let too_long = app
            .post_json("/api/auth/setup", &long_body, "", "", true)
            .await;
        assert_eq!(StatusCode::BAD_REQUEST, too_long.status);
    });
}

#[test]
fn download_supports_range_and_etag() {
    runtime(async {
        let app = TestApp::new(|_| {});
        app.write_file("上传/range.txt", b"0123456789");

        let uri = format!(
            "/api/files/download?path={}",
            encode("上传/range.txt")
        );

        let full = app.get(&uri).await;
        assert_eq!(StatusCode::OK, full.status);
        assert_eq!("10", full.header("content-length"));
        assert_eq!("bytes", full.header("accept-ranges"));
        let etag = full.header("etag");
        assert!(etag.starts_with('"'));
        assert_eq!(b"0123456789", full.body.as_slice());

        let ranged = app
            .send(build_request(
                Method::GET,
                &uri,
                None,
                None,
                None,
                None,
                false,
                &[("range", "bytes=2-5")],
            ))
            .await;
        assert_eq!(StatusCode::PARTIAL_CONTENT, ranged.status);
        assert_eq!(b"2345", ranged.body.as_slice());
        assert_eq!("bytes 2-5/10", ranged.header("content-range"));
        assert_eq!("4", ranged.header("content-length"));

        let cached = app
            .send(build_request(
                Method::GET,
                &uri,
                None,
                None,
                None,
                None,
                false,
                &[("if-none-match", &etag)],
            ))
            .await;
        assert_eq!(StatusCode::NOT_MODIFIED, cached.status);

        let invalid = app
            .send(build_request(
                Method::GET,
                &uri,
                None,
                None,
                None,
                None,
                false,
                &[("range", "bytes=99-100")],
            ))
            .await;
        assert_eq!(StatusCode::RANGE_NOT_SATISFIABLE, invalid.status);
        assert_eq!("bytes */10", invalid.header("content-range"));
    });
}

#[test]
fn preview_rejects_dangerous_types() {
    runtime(async {
        let app = TestApp::new(|_| {});
        app.write_file("上传/page.html", b"<html></html>");

        let preview = app
            .get(&format!(
                "/api/files/preview?path={}",
                encode("上传/page.html")
            ))
            .await;
        assert_eq!(StatusCode::UNSUPPORTED_MEDIA_TYPE, preview.status);
        assert!(preview.json()["error"].is_string());
    });
}

#[test]
fn zip_download_contains_entries() {
    runtime(async {
        let app = TestApp::new(|_| {});
        app.write_file("上传/a.txt", b"aaa");
        app.write_file("上传/sub/b.txt", b"bbb");

        let zip = app
            .get(&format!("/api/files/zip?path={}", encode("上传")))
            .await;
        assert_eq!(StatusCode::OK, zip.status);
        assert_eq!("application/zip", zip.header("content-type"));
        assert!(zip.header("content-disposition").contains(".zip"));
        assert!(zip.body.starts_with(b"PK"));

        let cursor = std::io::Cursor::new(zip.body.clone());
        let mut archive = zip::ZipArchive::new(cursor).unwrap();
        let mut names = Vec::new();
        for index in 0..archive.len() {
            names.push(archive.by_index(index).unwrap().name().to_string());
        }
        assert!(names.iter().any(|name| name == "上传/a.txt"));
        assert!(names.iter().any(|name| name == "上传/sub/b.txt"));
    });
}

#[test]
fn admin_crud_flow_requires_csrf() {
    runtime(async {
        let app = TestApp::new(|_| {});
        let (cookie, csrf) = app.setup_and_login().await;

        let without_csrf = app
            .post_json(
                "/api/files/folder",
                r#"{"path":"","name":"资料"}"#,
                &cookie,
                "",
                false,
            )
            .await;
        assert_eq!(StatusCode::FORBIDDEN, without_csrf.status);

        let created = app
            .post_json(
                "/api/files/folder",
                r#"{"path":"","name":"资料"}"#,
                &cookie,
                &csrf,
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, created.status);
        assert_eq!("资料", created.json()["entry"]["path"]);

        let renamed = app
            .post_json(
                "/api/files/rename",
                r#"{"path":"资料","name":"资料-新"}"#,
                &cookie,
                &csrf,
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, renamed.status);
        assert_eq!("资料-新", renamed.json()["entry"]["path"]);

        app.write_file("上传/move.txt", b"data");
        let moved = app
            .post_json(
                "/api/files/move",
                r#"{"path":"上传/move.txt","target":"资料-新"}"#,
                &cookie,
                &csrf,
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, moved.status);
        assert_eq!("资料-新/move.txt", moved.json()["entry"]["path"]);

        let deleted = app
            .post_json(
                "/api/files/delete",
                r#"{"paths":["资料-新/move.txt"]}"#,
                &cookie,
                &csrf,
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, deleted.status);
        assert_eq!(true, deleted.json()["items"][0]["ok"]);

        let trash = app.get_as("/api/trash", &cookie, "").await;
        assert_eq!(StatusCode::OK, trash.status);
        let items = trash.json()["items"].as_array().unwrap().clone();
        assert_eq!(1, items.len());
        let id = items[0]["id"].as_str().unwrap().to_string();

        let restored = app
            .post_json(
                "/api/trash/restore",
                &format!(r#"{{"id":"{id}"}}"#),
                &cookie,
                &csrf,
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, restored.status);
        assert_eq!("资料-新/move.txt", restored.json()["path"]);

        // 再次删除并彻底清除。
        let deleted = app
            .post_json(
                "/api/files/delete",
                r#"{"paths":["资料-新/move.txt"]}"#,
                &cookie,
                &csrf,
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, deleted.status);
        let trash = app.get_as("/api/trash", &cookie, "").await;
        let id = trash.json()["items"][0]["id"].as_str().unwrap().to_string();

        let purged = app
            .post_json(
                "/api/trash/purge",
                &format!(r#"{{"id":"{id}"}}"#),
                &cookie,
                &csrf,
                false,
            )
            .await;
        assert_eq!(StatusCode::OK, purged.status);

        // 清空回收站。
        app.write_file("上传/extra.txt", b"x");
        app.post_json(
            "/api/files/delete",
            r#"{"paths":["上传/extra.txt"]}"#,
            &cookie,
            &csrf,
            false,
        )
        .await;
        let cleared = app
            .post_json("/api/trash/clear", "", &cookie, &csrf, false)
            .await;
        assert_eq!(StatusCode::OK, cleared.status);
        assert_eq!(1, cleared.json()["count"]);

        let audit = app.get_as("/api/audit", &cookie, "").await;
        assert_eq!(StatusCode::OK, audit.status);
        assert!(!audit.json()["entries"].as_array().unwrap().is_empty());

        let unauth = app.get("/api/trash").await;
        assert_eq!(StatusCode::UNAUTHORIZED, unauth.status);
    });
}

#[test]
fn anonymous_upload_auto_renames() {
    runtime(async {
        let app = TestApp::new(|_| {});
        let boundary = "boundary-test-1";

        let body = multipart_body(boundary, "上传", "hello.txt", b"hello");
        let first = app
            .post_multipart("/api/files/upload", body, boundary, "", "")
            .await;
        assert_eq!(StatusCode::OK, first.status, "{}", first.text());
        assert_eq!("hello.txt", first.json()["entry"]["name"]);

        let body = multipart_body(boundary, "上传", "hello.txt", b"again");
        let second = app
            .post_multipart("/api/files/upload", body, boundary, "", "")
            .await;
        assert_eq!(StatusCode::OK, second.status);
        assert_eq!("hello (1).txt", second.json()["entry"]["name"]);

        assert!(app.public_root().join("上传").join("hello.txt").exists());
        assert!(app
            .public_root()
            .join("上传")
            .join("hello (1).txt")
            .exists());
    });
}

#[test]
fn upload_requires_multipart_and_respects_limits() {
    runtime(async {
        let app = TestApp::new(|settings| {
            settings.max_upload_bytes = 10;
        });

        let wrong_type = app
            .post_json("/api/files/upload", "{}", "", "", false)
            .await;
        assert_eq!(StatusCode::UNSUPPORTED_MEDIA_TYPE, wrong_type.status);

        let boundary = "boundary-test-2";
        let body = multipart_body(boundary, "上传", "big.txt", &vec![b'x'; 20]);
        let too_large = app
            .post_multipart("/api/files/upload", body, boundary, "", "")
            .await;
        assert_eq!(StatusCode::PAYLOAD_TOO_LARGE, too_large.status);

        let body = multipart_body(boundary, "上传", "ok.txt", b"1234567890");
        let ok = app
            .post_multipart("/api/files/upload", body, boundary, "", "")
            .await;
        assert_eq!(StatusCode::OK, ok.status);
    });
}

#[test]
fn anonymous_upload_can_be_disabled_and_rate_limited() {
    runtime(async {
        let app = TestApp::new(|settings| {
            settings.anonymous_upload = false;
        });
        let boundary = "boundary-test-3";
        let body = multipart_body(boundary, "上传", "denied.txt", b"x");
        let denied = app
            .post_multipart("/api/files/upload", body, boundary, "", "")
            .await;
        assert_eq!(StatusCode::UNAUTHORIZED, denied.status);

        let app = TestApp::new(|settings| {
            settings.anonymous_upload_rate_per_minute = 1;
        });
        let first = app
            .post_multipart(
                "/api/files/upload",
                multipart_body(boundary, "上传", "one.txt", b"x"),
                boundary,
                "",
                "",
            )
            .await;
        assert_eq!(StatusCode::OK, first.status);

        let second = app
            .post_multipart(
                "/api/files/upload",
                multipart_body(boundary, "上传", "two.txt", b"x"),
                boundary,
                "",
                "",
            )
            .await;
        assert_eq!(StatusCode::TOO_MANY_REQUESTS, second.status);
    });
}

#[test]
fn authenticated_upload_requires_csrf() {
    runtime(async {
        let app = TestApp::new(|_| {});
        let (cookie, csrf) = app.setup_and_login().await;
        let boundary = "boundary-test-4";

        let missing = app
            .post_multipart(
                "/api/files/upload",
                multipart_body(boundary, "上传", "a.txt", b"x"),
                boundary,
                &cookie,
                "",
            )
            .await;
        assert_eq!(StatusCode::FORBIDDEN, missing.status);

        let ok = app
            .post_multipart(
                "/api/files/upload",
                multipart_body(boundary, "上传", "a.txt", b"x"),
                boundary,
                &cookie,
                &csrf,
            )
            .await;
        assert_eq!(StatusCode::OK, ok.status);
    });
}

#[test]
fn qr_endpoint_returns_png() {
    runtime(async {
        let app = TestApp::new(|_| {});
        let qr = app.get("/api/system/qr").await;
        assert_eq!(StatusCode::OK, qr.status);
        assert_eq!("image/png", qr.header("content-type"));
        assert!(qr.body.starts_with(&[0x89, b'P', b'N', b'G']));
    });
}

#[test]
fn unknown_api_returns_json_404_and_security_headers() {
    runtime(async {
        let app = TestApp::new(|_| {});
        let missing = app.get("/api/nope").await;
        assert_eq!(StatusCode::NOT_FOUND, missing.status);
        assert!(missing.json()["error"].is_string());

        let health = app.get("/api/system/health").await;
        assert_eq!("nosniff", health.header("x-content-type-options"));
        assert_eq!("SAMEORIGIN", health.header("x-frame-options"));
        assert!(!health.header("content-security-policy").is_empty());
    });
}

fn runtime<F: std::future::Future<Output = ()>>(future: F) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future);
}
