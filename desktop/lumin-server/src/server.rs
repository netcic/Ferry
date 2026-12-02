use std::io::{self, SeekFrom};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, SystemTime};

use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, FromRequest, Multipart, RawQuery, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use chrono::{DateTime, Local, Utc};
use futures_core::Stream;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use crate::assets;
use crate::audit::AuditService;
use crate::auth::{self, AuthService, Session, COOKIE_NAME};
use crate::mime;
use crate::network;
use crate::rate_limiter::RateLimiter;
use crate::settings::SettingsService;
use crate::storage::{Area, StorageError, StorageService};
use crate::users::{UserService, UserLoginStatus};

// 对外展示版本 0.2.9；内部 Cargo/Tauri semver 固定为 0.2.9
pub const VERSION: &str = "0.2.9";

#[derive(Clone)]
pub struct AppState {
    pub settings: Arc<SettingsService>,
    pub auth: Arc<AuthService>,
    pub users: Arc<UserService>,
    pub storage: Arc<StorageService>,
    pub audit: Arc<AuditService>,
    pub upload_limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(settings: Arc<SettingsService>, auth: Arc<AuthService>) -> Self {
        let storage = Arc::new(StorageService::new(settings.clone()));
        let audit = Arc::new(AuditService::new(&settings.current().storage_root));
        let users = Arc::new(UserService::new(settings.clone()));
        Self {
            settings,
            auth,
            users,
            storage,
            audit,
            upload_limiter: Arc::new(RateLimiter::new()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClientInfo {
    pub ip: String,
    pub loopback: bool,
    pub user_agent: String,
}

pub fn build_router(state: AppState) -> Router {
    let settings = state.settings.current();
    let max_body = std::cmp::max(
        settings.max_upload_bytes.max(0) as usize + 1024 * 1024,
        2 * 1024 * 1024,
    );

    Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/app.css", get(app_css))
        .route("/app.js", get(app_js))
        .route("/favicon.ico", get(favicon))
        .route("/api/system/health", get(health))
        .route("/api/system/info", get(system_info))
        .route("/api/system/qr", get(qr_code))
        .route("/api/auth/me", get(auth_me))
        .route("/api/auth/setup", post(auth_setup))
        .route("/api/auth/login", post(auth_login))
        .route("/api/auth/logout", post(auth_logout))
        .route("/api/auth/register", post(auth_register))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/users/reset-password", post(reset_user_password))
        .route("/api/users/set-enabled", post(set_user_enabled))
        .route("/api/users/delete", post(delete_user))
        .route("/api/files", get(list_files))
        .route("/api/files/download", get(download_file))
        .route("/api/files/preview", get(preview_file))
        .route("/api/files/zip", get(zip_files))
        .route("/api/files/folder", post(create_folder))
        .route("/api/files/rename", post(rename_entry))
        .route("/api/files/move", post(move_entry))
        .route("/api/files/delete", post(delete_entries))
        .route("/api/files/upload", post(upload_file))
        .route("/api/trash", get(list_trash))
        .route("/api/trash/restore", post(restore_trash))
        .route("/api/trash/purge", post(purge_trash))
        .route("/api/trash/clear", post(clear_trash))
        .route("/api/audit", get(read_audit))
        .route("/dav", any(crate::webdav::handle))
        .route("/dav/", any(crate::webdav::handle))
        .route("/dav/{*path}", any(crate::webdav::handle))
        .fallback(fallback)
        .layer(DefaultBodyLimit::max(max_body))
        .layer(middleware::from_fn(track_client))
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}

// ---------------------------------------------------------------------------
// 中间件
// ---------------------------------------------------------------------------

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert("X-Content-Type-Options", HeaderValue::from_static("nosniff"));
    headers.insert("X-Frame-Options", HeaderValue::from_static("SAMEORIGIN"));
    headers.insert("Referrer-Policy", HeaderValue::from_static("no-referrer"));
    headers.insert(
        "Content-Security-Policy",
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; \
             style-src 'self' 'unsafe-inline'; script-src 'self'; frame-src 'self'; \
             object-src 'none'; base-uri 'none'",
        ),
    );
    response
}

async fn track_client(mut request: Request, next: Next) -> Response {
    let remote = request
        .extensions()
        .get::<ConnectInfo<std::net::SocketAddr>>()
        .map(|info| info.0);
    let (ip, loopback) = match remote {
        Some(address) => (address.ip().to_string(), address.ip().is_loopback()),
        None => ("unknown".to_string(), false),
    };
    let user_agent = request
        .headers()
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();

    request
        .extensions_mut()
        .insert(ClientInfo {
            ip,
            loopback,
            user_agent,
        });

    next.run(request).await
}

// ---------------------------------------------------------------------------
// 静态资源
// ---------------------------------------------------------------------------

async fn index() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, assets::INDEX_HTML_TYPE)],
        assets::INDEX_HTML,
    )
        .into_response()
}

async fn app_css() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, assets::APP_CSS_TYPE)],
        assets::APP_CSS,
    )
        .into_response()
}

async fn app_js() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, assets::APP_JS_TYPE)],
        assets::APP_JS,
    )
        .into_response()
}

async fn favicon() -> StatusCode {
    StatusCode::NO_CONTENT
}

// ---------------------------------------------------------------------------
// 系统信息
// ---------------------------------------------------------------------------

async fn health() -> Response {
    Json(json!({ "status": "ok", "version": VERSION })).into_response()
}

async fn system_info(State(state): State<AppState>) -> Response {
    let settings = state.settings.current();
    let stats = state.storage.stats();

    Json(json!({
        "version": VERSION,
        "siteName": settings.site_name,
        "anonymousUpload": settings.anonymous_upload,
        "requiresSetup": !state.auth.is_configured(),
        "maxUploadBytes": settings.max_upload_bytes,
        "defaultUploadFolder": settings.default_upload_folder,
        "storageRoot": settings.storage_root,
        "usedBytes": stats.used_bytes,
        "freeBytes": stats.free_bytes,
        "totalBytes": stats.total_bytes,
        "diskUsedBytes": stats.disk_used_bytes,
        "localUrl": format!("http://127.0.0.1:{}", settings.port),
        "lanUrls": network::lan_addresses()
            .into_iter()
            .map(|address| format!("http://{address}:{}", settings.port))
            .collect::<Vec<_>>(),
    }))
    .into_response()
}

async fn qr_code(State(state): State<AppState>, RawQuery(raw): RawQuery) -> Response {
    let settings = state.settings.current();
    let url = {
        let value = query_one(raw.as_deref(), "url");
        if value.trim().is_empty() {
            format!("http://127.0.0.1:{}", settings.port)
        } else {
            value
        }
    };

    if url.len() > 2000 {
        return json_error(StatusCode::BAD_REQUEST, "二维码内容过长");
    }

    let png = match crate::qr::png_bytes(&url) {
        Ok(png) => png,
        Err(message) if message == "二维码编码失败" => {
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, message)
        }
        Err(message) => return json_error(StatusCode::BAD_REQUEST, message),
    };

    let mut response = (StatusCode::OK, png).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/png"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );
    response
}

// ---------------------------------------------------------------------------
// 认证
// ---------------------------------------------------------------------------

async fn auth_me(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let session = session_of(&headers, &state.auth);
    match session {
        None => Json(json!({
            "configured": state.auth.is_configured(),
            "authenticated": false,
            "allowRegistration": state.settings.current().allow_registration,
        }))
        .into_response(),
        Some(session) => {
            let is_admin = session.principal == "admin";
            Json(json!({
                "configured": true,
                "authenticated": true,
                "csrf": session.csrf,
                "expiresAt": session.expires_at,
                "principal": session.principal,
                "role": if is_admin { "admin" } else { "user" },
                "username": session.principal,
                "allowRegistration": state.settings.current().allow_registration,
            }))
            .into_response()
        }
    }
}

async fn auth_setup(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    body: Bytes,
) -> Response {
    if !client.loopback {
        return json_error(
            StatusCode::FORBIDDEN,
            "请在主机上通过 127.0.0.1 完成初始化",
        );
    }

    let Some(request) = parse_json::<PasswordRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "密码不能为空");
    };
    let Some(password) = request.password.as_deref().filter(|value| !value.trim().is_empty())
    else {
        return json_error(StatusCode::BAD_REQUEST, "密码不能为空");
    };

    let length = password.chars().count();
    if !(8..=128).contains(&length) {
        return json_error(StatusCode::BAD_REQUEST, "密码长度需为 8–128 个字符");
    }

    if !state.auth.setup(password) {
        return json_error(StatusCode::CONFLICT, "管理员已初始化");
    }

    state
        .audit
        .write("setup", "admin", "admin", "success", &client.ip, &client.user_agent, 0)
        .await;
    Json(json!({ "ok": true })).into_response()
}

async fn auth_login(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    body: Bytes,
) -> Response {
    let Some(request) = parse_json::<LoginRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "登录参数不完整");
    };
    let Some(password) = request.password.as_deref().filter(|value| !value.is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "密码不能为空");
    };

    // username 为空 → 管理员密码登录（兼容现状）；非空 → 用户名登录。
    let username = request
        .username
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    match username {
        None => {
            let result = state.auth.login(password, &client.ip);
            match result.status {
                auth::LoginStatus::NotConfigured => {
                    json_error(StatusCode::CONFLICT, "管理员尚未初始化")
                }
                auth::LoginStatus::Locked => {
                    state
                        .audit
                        .write("login", "admin", "admin", "locked", &client.ip, &client.user_agent, 0)
                        .await;
                    json_error(
                        StatusCode::TOO_MANY_REQUESTS,
                        "登录失败次数过多，请 5 分钟后再试",
                    )
                }
                auth::LoginStatus::Invalid => {
                    state
                        .audit
                        .write("login", "admin", "admin", "invalid", &client.ip, &client.user_agent, 0)
                        .await;
                    json_error(StatusCode::UNAUTHORIZED, "密码不正确")
                }
                auth::LoginStatus::Ok => {
                    let session = result.session.expect("session");
                    state
                        .audit
                        .write("login", "admin", "admin", "success", &client.ip, &client.user_agent, 0)
                        .await;

                    let mut response = Json(json!({
                        "ok": true,
                        "csrf": session.csrf,
                        "expiresAt": session.expires_at,
                        "role": "admin",
                        "principal": session.principal,
                    }))
                    .into_response();
                    if let Ok(value) = HeaderValue::from_str(&session_cookie(&session)) {
                        response.headers_mut().append(header::SET_COOKIE, value);
                    }
                    response
                }
            }
        }
        Some(username) => {
            let result = state.users.verify_login(username, password);
            match result.status {
                UserLoginStatus::Locked => {
                    json_error(
                        StatusCode::TOO_MANY_REQUESTS,
                        "登录失败次数过多，请 5 分钟后再试",
                    )
                }
                UserLoginStatus::Disabled => {
                    state
                        .audit
                        .write("login", username, username, "disabled", &client.ip, &client.user_agent, 0)
                        .await;
                    json_error(StatusCode::FORBIDDEN, "账号已停用")
                }
                UserLoginStatus::Invalid => {
                    state
                        .audit
                        .write("login", username, username, "invalid", &client.ip, &client.user_agent, 0)
                        .await;
                    json_error(StatusCode::UNAUTHORIZED, "用户名或密码不正确")
                }
                UserLoginStatus::Ok => {
                    let name = result.username.expect("username");
                    let session = state.auth.create_session(&name);
                    state
                        .audit
                        .write("login", &name, &name, "success", &client.ip, &client.user_agent, 0)
                        .await;

                    let mut response = Json(json!({
                        "ok": true,
                        "csrf": session.csrf,
                        "expiresAt": session.expires_at,
                        "role": "user",
                        "principal": session.principal,
                    }))
                    .into_response();
                    if let Ok(value) = HeaderValue::from_str(&session_cookie(&session)) {
                        response.headers_mut().append(header::SET_COOKIE, value);
                    }
                    response
                }
            }
        }
    }
}

async fn auth_register(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    body: Bytes,
) -> Response {
    if !state.settings.current().allow_registration {
        return json_error(StatusCode::FORBIDDEN, "注册已关闭");
    }

    let Some(request) = parse_json::<RegisterRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "注册参数不完整");
    };
    let Some(password) = request
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return json_error(StatusCode::BAD_REQUEST, "注册参数不完整");
    };

    let settings = state.settings.current();
    let reserved = [
        settings.public_folder.clone(),
        settings.private_folder.clone(),
    ];
    match state.users.create(request.username.as_deref().unwrap_or_default(), password, &reserved) {
        Ok(record) => {
            state
                .audit
                .write("register", &record.username, &record.username, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true, "username": record.username })).into_response()
        }
        Err(message) if message == "用户名已存在" => {
            json_error(StatusCode::CONFLICT, message)
        }
        Err(message) => json_error(StatusCode::BAD_REQUEST, message),
    }
}

async fn auth_logout(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
) -> Response {
    let actor = session_of(&headers, &state.auth)
        .map(|session| session.principal)
        .unwrap_or_else(|| "anonymous".to_string());
    let token = cookie_value(&headers, COOKIE_NAME);
    state.auth.logout(token.as_deref());
    state
        .audit
        .write("logout", &actor, &actor, "success", &client.ip, &client.user_agent, 0)
        .await;

    let mut response = Json(json!({ "ok": true })).into_response();
    if let Ok(value) = HeaderValue::from_str(&delete_cookie()) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
    response
}

// ---------------------------------------------------------------------------
// 用户管理（仅管理员）
// ---------------------------------------------------------------------------

async fn list_users(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(error) = require_admin(&headers, &state.auth, false) {
        return error;
    }

    Json(json!({ "users": state.users.list() })).into_response()
}

async fn create_user(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(error) = require_admin(&headers, &state.auth, true) {
        return error;
    }

    let Some(request) = parse_json::<RegisterRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "用户参数不完整");
    };
    let Some(password) = request
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return json_error(StatusCode::BAD_REQUEST, "用户参数不完整");
    };

    let settings = state.settings.current();
    let reserved = [
        settings.public_folder.clone(),
        settings.private_folder.clone(),
    ];
    match state.users.create(request.username.as_deref().unwrap_or_default(), password, &reserved) {
        Ok(record) => {
            state
                .audit
                .write("user.create", "admin", &record.username, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({
                "ok": true,
                "user": {
                    "username": record.username,
                    "enabled": record.enabled,
                    "createdAt": record.created_at,
                    "updatedAt": record.updated_at,
                }
            }))
            .into_response()
        }
        Err(message) if message == "用户名已存在" => {
            json_error(StatusCode::CONFLICT, message)
        }
        Err(message) => json_error(StatusCode::BAD_REQUEST, message),
    }
}

async fn reset_user_password(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(error) = require_admin(&headers, &state.auth, true) {
        return error;
    }

    let Some(request) = parse_json::<ResetPasswordRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "重置密码参数不完整");
    };
    let Some(username) = non_empty(&request.username) else {
        return json_error(StatusCode::BAD_REQUEST, "重置密码参数不完整");
    };
    let Some(password) = request
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return json_error(StatusCode::BAD_REQUEST, "重置密码参数不完整");
    };

    match state.users.reset_password(username, password) {
        Ok(()) => {
            state.auth.revoke_principal(username);
            state
                .audit
                .write("user.reset-password", "admin", username, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true })).into_response()
        }
        Err(message) => json_error(StatusCode::BAD_REQUEST, message),
    }
}

async fn set_user_enabled(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(error) = require_admin(&headers, &state.auth, true) {
        return error;
    }

    let Some(request) = parse_json::<SetEnabledRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "参数不完整");
    };
    let Some(username) = non_empty(&request.username) else {
        return json_error(StatusCode::BAD_REQUEST, "参数不完整");
    };

    match state.users.set_enabled(username, request.enabled.unwrap_or(true)) {
        Ok(summary) => {
            // 停用立即踢下线；启用无需处理会话。
            if !summary.enabled {
                state.auth.revoke_principal(username);
            }
            state
                .audit
                .write(
                    "user.set-enabled",
                    "admin",
                    username,
                    if summary.enabled { "enabled" } else { "disabled" },
                    &client.ip,
                    &client.user_agent,
                    0,
                )
                .await;
            Json(json!({ "ok": true, "user": summary })).into_response()
        }
        Err(message) => json_error(StatusCode::BAD_REQUEST, message),
    }
}

async fn delete_user(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(error) = require_admin(&headers, &state.auth, true) {
        return error;
    }

    let Some(request) = parse_json::<RegisterRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "参数不完整");
    };
    let Some(username) = non_empty(&request.username) else {
        return json_error(StatusCode::BAD_REQUEST, "参数不完整");
    };

    // 私有区整体移入回收站（可恢复）；目录不存在时跳过。
    let trashed = match state.storage.trash_user_area(username) {
        Ok(item) => item,
        Err(error) => return storage_error(error),
    };

    match state.users.delete(username) {
        Ok(()) => {
            state.auth.revoke_principal(username);
            state
                .audit
                .write("user.delete", "admin", username, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true, "trashed": trashed })).into_response()
        }
        Err(message) => json_error(StatusCode::BAD_REQUEST, message),
    }
}

// ---------------------------------------------------------------------------
// 文件
// ---------------------------------------------------------------------------

async fn list_files(State(state): State<AppState>, headers: HeaderMap, RawQuery(raw): RawQuery) -> Response {
    let path = query_one(raw.as_deref(), "path");
    let area = query_one(raw.as_deref(), "area");
    let user = query_one(raw.as_deref(), "user");

    let (area, username) = match resolve_area(&state, &headers, &area, &user) {
        Ok(value) => value,
        Err(error) => return error,
    };
    match state.storage.list(Some(&path), area, username.as_deref()) {
        Ok(listing) => Json(listing).into_response(),
        Err(error) => storage_error(error),
    }
}

async fn download_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Response {
    let path = query_one(raw.as_deref(), "path");
    let area = query_one(raw.as_deref(), "area");
    let user = query_one(raw.as_deref(), "user");
    let (area, username) = match resolve_area(&state, &headers, &area, &user) {
        Ok(value) => value,
        Err(error) => return error,
    };

    match state
        .storage
        .get_file(Some(&path), area, username.as_deref())
    {
        Ok(file) => {
            let content_type = mime::for_download(&file.entry.mime);
            serve_file(&headers, file.full_path, content_type, Some(file.entry.name)).await
        }
        Err(error) => storage_error(error),
    }
}

async fn preview_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Response {
    let path = query_one(raw.as_deref(), "path");
    let area = query_one(raw.as_deref(), "area");
    let user = query_one(raw.as_deref(), "user");
    let (area, username) = match resolve_area(&state, &headers, &area, &user) {
        Ok(value) => value,
        Err(error) => return error,
    };

    match state
        .storage
        .get_file(Some(&path), area, username.as_deref())
    {
        Ok(file) => {
            let preview = mime::for_preview(&file.entry.mime);
            if preview.is_empty() {
                return json_error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "该文件类型不支持预览");
            }
            serve_file(&headers, file.full_path, preview, None).await
        }
        Err(error) => storage_error(error),
    }
}

async fn zip_files(State(state): State<AppState>, headers: HeaderMap, RawQuery(raw): RawQuery) -> Response {
    let mut paths = query_all(raw.as_deref(), "path");
    if paths.is_empty() {
        paths.push(String::new());
    }
    let area = query_one(raw.as_deref(), "area");
    let user = query_one(raw.as_deref(), "user");
    let (area, username) = match resolve_area(&state, &headers, &area, &user) {
        Ok(value) => value,
        Err(error) => return error,
    };

    let files = match state
        .storage
        .collect_files_for_zip(&paths, area, username.as_deref())
    {
        Ok(files) => files,
        Err(error) => return storage_error(error),
    };

    if files.is_empty() {
        return json_error(StatusCode::NOT_FOUND, "没有可压缩的文件");
    }

    let name = if paths.len() == 1 && !paths[0].is_empty() {
        format!(
            "{}.zip",
            Path::new(&paths[0])
                .file_name()
                .map(|value| value.to_string_lossy().to_string())
                .unwrap_or_else(|| "Lumin".to_string())
        )
    } else {
        format!("Lumin-{}.zip", Local::now().format("%Y%m%d-%H%M"))
    };

    let temp_root = state.storage.temp_root();
    if let Err(error) = std::fs::create_dir_all(&temp_root) {
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("压缩失败：{error}"),
        );
    }

    let destination = temp_root.join(format!("zip-{}.zip", auth::random_hex(24)));
    let mut guard = TempFileGuard::new(destination.clone());
    let source_files = files.clone();

    let build = tokio::task::spawn_blocking(move || build_zip(&source_files, &destination)).await;
    match build {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("压缩失败：{error}"),
            );
        }
        Err(error) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("压缩失败：{error}"),
            );
        }
    }

    let size = std::fs::metadata(guard.path())
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    let path = guard.take();

    let file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("压缩失败：{error}"),
            );
        }
    };

    let stream = DeleteOnDropStream {
        inner: Box::pin(ReaderStream::new(file)),
        path,
    };

    let mut response = Body::from_stream(stream).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&content_disposition(&name))
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&size.to_string()).unwrap(),
    );
    response
}

async fn create_folder(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(request) = parse_json::<AreaFolderRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "目录名不能为空");
    };
    // 公共区写仅管理员；私有区写需登录（本人或管理员指定用户）。
    let (session, area, username) = match authorize_write(&state, &headers, &request.area, &request.user) {
        Ok(value) => value,
        Err(error) => return error,
    };
    let Some(name) = request.name.as_deref().filter(|value| !value.trim().is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "目录名不能为空");
    };

    match state
        .storage
        .create_folder(request.path.as_deref(), name, area, username.as_deref())
    {
        Ok(entry) => {
            state
                .audit
                .write("mkdir", &session.principal, &entry.path, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true, "entry": entry })).into_response()
        }
        Err(error) => {
            state
                .audit
                .write(
                    "mkdir",
                    &session.principal,
                    request.path.as_deref().unwrap_or(""),
                    "fail",
                    &client.ip,
                    &client.user_agent,
                    0,
                )
                .await;
            storage_error(error)
        }
    }
}

async fn rename_entry(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(request) = parse_json::<AreaRenameRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "重命名参数不完整");
    };
    let (session, area, username) = match authorize_write(&state, &headers, &request.area, &request.user) {
        Ok(value) => value,
        Err(error) => return error,
    };
    let Some(path) = request.path.as_deref().filter(|value| !value.trim().is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "重命名参数不完整");
    };
    let Some(name) = request.name.as_deref().filter(|value| !value.trim().is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "重命名参数不完整");
    };

    match state.storage.rename(Some(path), name, area, username.as_deref()) {
        Ok(entry) => {
            state
                .audit
                .write("rename", &session.principal, &entry.path, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true, "entry": entry })).into_response()
        }
        Err(error) => storage_error(error),
    }
}

async fn move_entry(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(request) = parse_json::<AreaMoveRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "移动参数不完整");
    };
    let (session, area, username) = match authorize_write(&state, &headers, &request.area, &request.user) {
        Ok(value) => value,
        Err(error) => return error,
    };
    let Some(path) = request.path.as_deref().filter(|value| !value.trim().is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "移动参数不完整");
    };

    match state.storage.move_item(
        Some(path),
        request.target.as_deref(),
        area,
        username.as_deref(),
    ) {
        Ok(entry) => {
            state
                .audit
                .write("move", &session.principal, &entry.path, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true, "entry": entry })).into_response()
        }
        Err(error) => storage_error(error),
    }
}

async fn delete_entries(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(request) = parse_json::<AreaDeleteRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "请选择要删除的文件");
    };
    let (session, area, username) = match authorize_write(&state, &headers, &request.area, &request.user) {
        Ok(value) => value,
        Err(error) => return error,
    };
    let Some(paths) = request.paths.filter(|paths| !paths.is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "请选择要删除的文件");
    };

    let mut results = Vec::new();
    for path in paths {
        match state
            .storage
            .trash(Some(&path), area, username.as_deref(), &session.principal)
        {
            Ok(item) => {
                state
                    .audit
                    .write(
                        "delete",
                        &session.principal,
                        &path,
                        "success",
                        &client.ip,
                        &client.user_agent,
                        item.size,
                    )
                    .await;
                results.push(json!({ "path": path, "ok": true, "item": item }));
            }
            Err(error) => {
                state
                    .audit
                    .write(
                        "delete",
                        &session.principal,
                        &path,
                        "fail",
                        &client.ip,
                        &client.user_agent,
                        0,
                    )
                    .await;
                results.push(json!({ "path": path, "ok": false, "error": error.message }));
            }
        }
    }

    Json(json!({ "ok": true, "items": results })).into_response()
}

async fn upload_file(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    request: Request,
) -> Response {
    let settings = state.settings.current();
    let session = session_of(&headers, &state.auth);

    if session.is_none() && !settings.anonymous_upload {
        return json_error(StatusCode::UNAUTHORIZED, "匿名上传已关闭");
    }

    if session.is_none() {
        if !state.upload_limiter.try_acquire(
            &client.ip,
            settings.anonymous_upload_rate_per_minute,
            Duration::from_secs(60),
        ) {
            state
                .audit
                .write("upload", "anonymous", "", "ratelimited", &client.ip, &client.user_agent, 0)
                .await;
            return json_error(StatusCode::TOO_MANY_REQUESTS, "上传过于频繁，请稍后再试");
        }
    } else if let Some(session) = session.as_ref() {
        if !csrf_ok(&headers, session) {
            return json_error(StatusCode::FORBIDDEN, "CSRF 校验失败");
        }
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if !content_type
        .to_ascii_lowercase()
        .starts_with("multipart/form-data")
    {
        return json_error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "需要 multipart/form-data 请求");
    }

    let mut multipart = match Multipart::from_request(request, &()).await {
        Ok(multipart) => multipart,
        Err(_) => return json_error(StatusCode::BAD_REQUEST, "multipart 请求格式错误"),
    };

    let temp_root = state.storage.temp_root();
    if let Err(error) = std::fs::create_dir_all(&temp_root) {
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("上传失败：{error}"),
        );
    }

    let temp_file = temp_root.join(format!("{}.part", auth::random_hex(24)));
    let mut guard = TempFileGuard::new(temp_file.clone());
    let mut directory: Option<String> = None;
    let mut area_param: Option<String> = None;
    let mut user_param: Option<String> = None;
    let mut uploaded_name: Option<String> = None;
    let mut written: i64 = 0;

    loop {
        let mut field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(_) => return json_error(StatusCode::BAD_REQUEST, "multipart 请求格式错误"),
        };

        let field_name = field.name().map(|value| value.to_string());
        let file_name = field.file_name().map(|value| value.to_string());

        if field_name.as_deref() == Some("path") {
            let text = field.text().await.unwrap_or_default();
            directory = Some(text.trim().to_string());
            continue;
        }

        if field_name.as_deref() == Some("area") {
            area_param = Some(field.text().await.unwrap_or_default());
            continue;
        }

        if field_name.as_deref() == Some("user") {
            user_param = Some(field.text().await.unwrap_or_default());
            continue;
        }

        let Some(raw_name) = file_name else {
            continue;
        };
        uploaded_name = Some(decode_file_name(&raw_name));
        written = 0;

        let mut file = match tokio::fs::File::create(&temp_file).await {
            Ok(file) => file,
            Err(error) => {
                return json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("上传失败：{error}"),
                );
            }
        };

        loop {
            match field.chunk().await {
                Ok(Some(chunk)) => {
                    written += chunk.len() as i64;
                    if settings.max_upload_bytes > 0 && written > settings.max_upload_bytes {
                        return json_error(StatusCode::PAYLOAD_TOO_LARGE, "文件超过单文件大小限制");
                    }

                    use tokio::io::AsyncWriteExt as _;
                    if let Err(error) = file.write_all(&chunk).await {
                        return json_error(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            format!("上传失败：{error}"),
                        );
                    }
                }
                Ok(None) => break,
                Err(_) => return json_error(StatusCode::BAD_REQUEST, "multipart 请求格式错误"),
            }
        }
    }

    let Some(raw_name) = uploaded_name else {
        return json_error(StatusCode::BAD_REQUEST, "未找到上传文件");
    };

    // 会话与区域判定：匿名仅限公共区（受开关+限流，已在前面校验）；
    // 登录用户走 resolve_area（私有区限本人，管理员可指定 user）。
    let session = session_of(&headers, &state.auth);
    let (area, username, actor) = match session.as_ref() {
        None => {
            let area_text = area_param.as_deref().unwrap_or_default().trim();
            if area_text.eq_ignore_ascii_case("private") {
                return json_error(StatusCode::UNAUTHORIZED, "需要登录后才能访问私有区");
            }
            (Area::Public, None, "anonymous".to_string())
        }
        Some(session) => {
            let (area, username) = match resolve_area(
                &state,
                &headers,
                area_param.as_deref().unwrap_or_default().trim(),
                user_param.as_deref().unwrap_or_default().trim(),
            ) {
                Ok(value) => value,
                Err(error) => return error,
            };
            (area, username, session.principal.clone())
        }
    };

    match state.storage.commit_upload(
        directory.as_deref(),
        guard.path(),
        &raw_name,
        area,
        username.as_deref(),
    ) {
        Ok(entry) => {
            guard.take();
            state
                .audit
                .write(
                    "upload",
                    &actor,
                    &entry.path,
                    "success",
                    &client.ip,
                    &client.user_agent,
                    entry.size,
                )
                .await;
            Json(json!({ "ok": true, "entry": entry })).into_response()
        }
        Err(error) => {
            state
                .audit
                .write(
                    "upload",
                    &actor,
                    directory.as_deref().unwrap_or(""),
                    "fail",
                    &client.ip,
                    &client.user_agent,
                    written,
                )
                .await;
            storage_error(error)
        }
    }
}

// ---------------------------------------------------------------------------
// 回收站 / 审计
// ---------------------------------------------------------------------------

async fn list_trash(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(session) = session_of(&headers, &state.auth) else {
        return json_error(StatusCode::UNAUTHORIZED, "需要登录");
    };

    let mut items = state.storage.list_trash();
    // 用户仅见自己删除的条目；管理员全见。旧条目（owner 为空）视为 admin。
    if session.principal != "admin" {
        items.retain(|item| item.owner == session.principal);
    }

    Json(json!({ "items": items })).into_response()
}

async fn restore_trash(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(session) = session_of(&headers, &state.auth) else {
        return json_error(StatusCode::UNAUTHORIZED, "需要登录");
    };

    let Some(request) = parse_json::<TrashIdRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "回收站标识不能为空");
    };
    let Some(id) = request.id.as_deref().filter(|value| !value.trim().is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "回收站标识不能为空");
    };

    // 用户只能恢复自己的条目；管理员可恢复全部。
    if session.principal != "admin" {
        match state.storage.trash_owner(id) {
            Ok(owner) if owner == session.principal => {}
            Ok(_) => return json_error(StatusCode::FORBIDDEN, "只能恢复自己删除的文件"),
            Err(error) => return storage_error(error),
        }
    }

    match state.storage.restore(id) {
        Ok(path) => {
            state
                .audit
                .write("restore", &session.principal, &path, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true, "path": path })).into_response()
        }
        Err(error) => storage_error(error),
    }
}

async fn purge_trash(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(session) = session_of(&headers, &state.auth) else {
        return json_error(StatusCode::UNAUTHORIZED, "需要登录");
    };

    let Some(request) = parse_json::<TrashIdRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "回收站标识不能为空");
    };
    let Some(id) = request.id.as_deref().filter(|value| !value.trim().is_empty()) else {
        return json_error(StatusCode::BAD_REQUEST, "回收站标识不能为空");
    };

    if session.principal != "admin" {
        match state.storage.trash_owner(id) {
            Ok(owner) if owner == session.principal => {}
            Ok(_) => return json_error(StatusCode::FORBIDDEN, "只能彻底删除自己删除的文件"),
            Err(error) => return storage_error(error),
        }
    }

    match state.storage.purge(id) {
        Ok(()) => {
            state
                .audit
                .write("purge", &session.principal, id, "success", &client.ip, &client.user_agent, 0)
                .await;
            Json(json!({ "ok": true })).into_response()
        }
        Err(error) => storage_error(error),
    }
}

async fn clear_trash(
    State(state): State<AppState>,
    Extension(client): Extension<ClientInfo>,
    headers: HeaderMap,
) -> Response {
    if let Err(error) = require_admin(&headers, &state.auth, true) {
        return error;
    }

    let items = state.storage.list_trash();
    for item in &items {
        let _ = state.storage.purge(&item.id);
    }

    state
        .audit
        .write(
            "purge-all",
            "admin",
            &format!("{} items", items.len()),
            "success",
            &client.ip,
            &client.user_agent,
            0,
        )
        .await;
    Json(json!({ "ok": true, "count": items.len() })).into_response()
}

async fn read_audit(
    State(state): State<AppState>,
    headers: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Response {
    if let Err(error) = require_admin(&headers, &state.auth, false) {
        return error;
    }

    let limit = query_one(raw.as_deref(), "limit")
        .parse::<i32>()
        .unwrap_or(200);
    Json(json!({ "entries": state.audit.read_recent(limit).await })).into_response()
}

async fn fallback(uri: Uri) -> Response {
    if uri.path().starts_with("/api") {
        json_error(StatusCode::NOT_FOUND, "接口不存在")
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

// ---------------------------------------------------------------------------
// 请求体
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct PasswordRequest {
    password: Option<String>,
}

#[derive(Deserialize)]
struct LoginRequest {
    username: Option<String>,
    password: Option<String>,
}

#[derive(Deserialize)]
struct RegisterRequest {
    username: Option<String>,
    password: Option<String>,
}

#[derive(Deserialize)]
struct ResetPasswordRequest {
    username: Option<String>,
    password: Option<String>,
}

#[derive(Deserialize)]
struct SetEnabledRequest {
    username: Option<String>,
    enabled: Option<bool>,
}

#[derive(Deserialize)]
struct AreaFolderRequest {
    path: Option<String>,
    name: Option<String>,
    #[serde(default)]
    area: String,
    #[serde(default)]
    user: String,
}

#[derive(Deserialize)]
struct AreaRenameRequest {
    path: Option<String>,
    name: Option<String>,
    #[serde(default)]
    area: String,
    #[serde(default)]
    user: String,
}

#[derive(Deserialize)]
struct AreaMoveRequest {
    path: Option<String>,
    target: Option<String>,
    #[serde(default)]
    area: String,
    #[serde(default)]
    user: String,
}

#[derive(Deserialize)]
struct AreaDeleteRequest {
    paths: Option<Vec<String>>,
    #[serde(default)]
    area: String,
    #[serde(default)]
    user: String,
}

#[derive(Deserialize)]
struct TrashIdRequest {
    id: Option<String>,
}

fn parse_json<T: for<'de> Deserialize<'de>>(body: &Bytes) -> Option<T> {
    serde_json::from_slice::<T>(body).ok()
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|text| !text.is_empty())
}

// ---------------------------------------------------------------------------
// 工具
// ---------------------------------------------------------------------------

fn json_error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({ "error": message.into() }))).into_response()
}

fn storage_error(error: StorageError) -> Response {
    json_error(
        StatusCode::from_u16(error.status).unwrap_or(StatusCode::BAD_REQUEST),
        error.message,
    )
}

fn session_of(headers: &HeaderMap, auth: &AuthService) -> Option<Session> {
    auth.validate(cookie_value(headers, COOKIE_NAME).as_deref())
}

fn require_admin(
    headers: &HeaderMap,
    auth: &AuthService,
    require_csrf: bool,
) -> Result<Session, Response> {
    let Some(session) = session_of(headers, auth) else {
        return Err(json_error(StatusCode::UNAUTHORIZED, "需要管理员登录"));
    };

    if session.principal != "admin" {
        return Err(json_error(StatusCode::FORBIDDEN, "需要管理员权限"));
    }

    if require_csrf && !csrf_ok(headers, &session) {
        return Err(json_error(StatusCode::FORBIDDEN, "CSRF 校验失败"));
    }

    Ok(session)
}

fn require_session(
    headers: &HeaderMap,
    auth: &AuthService,
    require_csrf: bool,
) -> Result<Session, Response> {
    let Some(session) = session_of(headers, auth) else {
        return Err(json_error(StatusCode::UNAUTHORIZED, "需要登录"));
    };

    if require_csrf && !csrf_ok(headers, &session) {
        return Err(json_error(StatusCode::FORBIDDEN, "CSRF 校验失败"));
    }

    Ok(session)
}

/// 解析文件读取区域（GET 类接口）：public 匿名可读；private 需登录——
/// 普通用户强制本人（传入 user 参数不一致时 403），管理员可指定目标用户。
fn resolve_area(
    state: &AppState,
    headers: &HeaderMap,
    area_param: &str,
    user_param: &str,
) -> Result<(Area, Option<String>), Response> {
    if !area_param.is_empty() && !area_param.eq_ignore_ascii_case("public") && !area_param.eq_ignore_ascii_case("private") {
        return Err(json_error(StatusCode::BAD_REQUEST, "区域参数无效"));
    }

    if area_param.eq_ignore_ascii_case("private") {
        let session = require_session(headers, &state.auth, false)?;
        if session.principal == "admin" {
            if user_param.trim().is_empty() {
                return Err(json_error(StatusCode::BAD_REQUEST, "缺少目标用户"));
            }
            return Ok((Area::Private, Some(user_param.trim().to_string())));
        }
        if !user_param.trim().is_empty() && user_param.trim() != session.principal {
            return Err(json_error(StatusCode::FORBIDDEN, "只能访问自己的私有区"));
        }
        return Ok((Area::Private, Some(session.principal.clone())));
    }

    Ok((Area::Public, None))
}

/// 解析写操作区域（POST 类接口）：public 仅管理员；private 需登录
/// （本人或管理员指定用户），CSRF 必检。
fn authorize_write(
    state: &AppState,
    headers: &HeaderMap,
    area_param: &str,
    user_param: &str,
) -> Result<(Session, Area, Option<String>), Response> {
    if !area_param.is_empty() && !area_param.eq_ignore_ascii_case("public") && !area_param.eq_ignore_ascii_case("private") {
        return Err(json_error(StatusCode::BAD_REQUEST, "区域参数无效"));
    }

    if area_param.eq_ignore_ascii_case("private") {
        let session = require_session(headers, &state.auth, true)?;
        if session.principal == "admin" {
            if user_param.trim().is_empty() {
                return Err(json_error(StatusCode::BAD_REQUEST, "缺少目标用户"));
            }
            return Ok((session, Area::Private, Some(user_param.trim().to_string())));
        }
        if !user_param.trim().is_empty() && user_param.trim() != session.principal {
            return Err(json_error(StatusCode::FORBIDDEN, "只能操作自己的私有区"));
        }
        let principal = session.principal.clone();
        return Ok((session, Area::Private, Some(principal)));
    }

    let session = require_admin(headers, &state.auth, true)?;
    Ok((session, Area::Public, None))
}

fn csrf_ok(headers: &HeaderMap, session: &Session) -> bool {
    headers
        .get("X-LG-CSRF")
        .and_then(|value| value.to_str().ok())
        .map(|value| !value.is_empty() && value == session.csrf)
        .unwrap_or(false)
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for pair in raw.split(';') {
        let pair = pair.trim();
        if let Some((key, value)) = pair.split_once('=') {
            if key.trim() == name {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

fn session_cookie(session: &Session) -> String {
    format!(
        "{COOKIE_NAME}={}; Path=/; HttpOnly; SameSite=Strict; Expires={}",
        session.token,
        http_date(&session.expires_at)
    )
}

fn delete_cookie() -> String {
    format!(
        "{COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Strict; Expires=Thu, 01 Jan 1970 00:00:00 GMT"
    )
}

fn http_date(value: &DateTime<Utc>) -> String {
    value.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}

fn query_pairs(raw: Option<&str>) -> Vec<(String, String)> {
    url::form_urlencoded::parse(raw.unwrap_or("").as_bytes())
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

fn query_one(raw: Option<&str>, name: &str) -> String {
    query_pairs(raw)
        .into_iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
        .unwrap_or_default()
}

fn query_all(raw: Option<&str>, name: &str) -> Vec<String> {
    query_pairs(raw)
        .into_iter()
        .filter(|(key, _)| key == name)
        .map(|(_, value)| value)
        .collect()
}

fn decode_file_name(raw: &str) -> String {
    let trimmed = raw.trim_matches('"');
    percent_encoding::percent_decode_str(trimmed)
        .decode_utf8()
        .map(|value| value.to_string())
        .unwrap_or_else(|_| trimmed.to_string())
}

fn content_disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii() && !matches!(ch, '"' | '\\') && !ch.is_control() {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let encoded = percent_encoding::utf8_percent_encode(name, percent_encoding::NON_ALPHANUMERIC);
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

// ---------------------------------------------------------------------------
// 文件响应（Range / ETag / Last-Modified）
// ---------------------------------------------------------------------------

async fn serve_file(
    headers: &HeaderMap,
    path: PathBuf,
    content_type: String,
    download_name: Option<String>,
) -> Response {
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(_) => return json_error(StatusCode::NOT_FOUND, "文件不存在"),
    };

    let length = metadata.len();
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let modified_at = DateTime::<Utc>::from(modified);
    let etag = format!("\"{:x}-{:x}\"", length, modified_at.timestamp());

    let mut base = HeaderMap::new();
    if let Ok(value) = HeaderValue::from_str(&content_type) {
        base.insert(header::CONTENT_TYPE, value);
    }
    base.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    base.insert(header::ETAG, HeaderValue::from_str(&etag).unwrap());
    base.insert(
        header::LAST_MODIFIED,
        HeaderValue::from_str(&http_date(&modified_at)).unwrap(),
    );
    if let Some(name) = download_name.as_deref() {
        if let Ok(value) = HeaderValue::from_str(&content_disposition(name)) {
            base.insert(header::CONTENT_DISPOSITION, value);
        }
    }

    if let Some(if_none_match) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
    {
        if if_none_match.trim() == "*" || if_none_match.contains(&etag) {
            return not_modified(base);
        }
    }

    if let Some(if_modified_since) = headers
        .get(header::IF_MODIFIED_SINCE)
        .and_then(|value| value.to_str().ok())
    {
        if let Ok(since) =
            DateTime::parse_from_str(if_modified_since.trim(), "%a, %d %b %Y %H:%M:%S GMT")
        {
            if modified_at.timestamp() <= since.timestamp() {
                return not_modified(base);
            }
        }
    }

    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .filter(|_| if_range_ok(headers, &etag, &modified_at));

    let Some(range) = range else {
        let file = match tokio::fs::File::open(&path).await {
            Ok(file) => file,
            Err(_) => return json_error(StatusCode::NOT_FOUND, "文件不存在"),
        };

        let mut response = Body::from_stream(ReaderStream::new(file)).into_response();
        let response_headers = response.headers_mut();
        for (name, value) in base.iter() {
            response_headers.insert(name.clone(), value.clone());
        }
        response_headers.insert(
            header::CONTENT_LENGTH,
            HeaderValue::from_str(&length.to_string()).unwrap(),
        );
        return response;
    };

    let Some((start, end)) = parse_range(range, length) else {
        let mut response = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        response.headers_mut().insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes */{length}")).unwrap(),
        );
        for (name, value) in base.iter() {
            response.headers_mut().insert(name.clone(), value.clone());
        }
        return response;
    };

    let file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(_) => return json_error(StatusCode::NOT_FOUND, "文件不存在"),
    };
    let mut file = file;
    if file.seek(SeekFrom::Start(start)).await.is_err() {
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, "读取文件失败");
    }

    let count = end - start + 1;
    let mut response = Body::from_stream(ReaderStream::new(file.take(count))).into_response();
    *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    let response_headers = response.headers_mut();
    for (name, value) in base.iter() {
        response_headers.insert(name.clone(), value.clone());
    }
    response_headers.insert(
        header::CONTENT_RANGE,
        HeaderValue::from_str(&format!("bytes {start}-{end}/{length}")).unwrap(),
    );
    response_headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&count.to_string()).unwrap(),
    );
    response
}

fn not_modified(base: HeaderMap) -> Response {
    let mut response = StatusCode::NOT_MODIFIED.into_response();
    for (name, value) in base.iter() {
        response.headers_mut().insert(name.clone(), value.clone());
    }
    response
}

fn if_range_ok(headers: &HeaderMap, etag: &str, modified_at: &DateTime<Utc>) -> bool {
    let Some(value) = headers
        .get(header::IF_RANGE)
        .and_then(|value| value.to_str().ok())
    else {
        return true;
    };

    let value = value.trim();
    if value == etag {
        return true;
    }

    if let Ok(date) = DateTime::parse_from_str(value, "%a, %d %b %Y %H:%M:%S GMT") {
        return modified_at.timestamp() <= date.timestamp();
    }

    false
}

fn parse_range(value: &str, length: u64) -> Option<(u64, u64)> {
    let value = value.trim();
    let body = value.strip_prefix("bytes=")?;
    if body.contains(',') {
        return None;
    }

    let (start_text, end_text) = body.split_once('-')?;
    if length == 0 {
        return None;
    }

    if start_text.is_empty() {
        let suffix: u64 = end_text.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = length.saturating_sub(suffix);
        return Some((start, length - 1));
    }

    let start: u64 = start_text.trim().parse().ok()?;
    if start >= length {
        return None;
    }

    let end = if end_text.trim().is_empty() {
        length - 1
    } else {
        let end: u64 = end_text.trim().parse().ok()?;
        if end < start {
            return None;
        }
        std::cmp::min(end, length - 1)
    };

    Some((start, end))
}

// ---------------------------------------------------------------------------
// ZIP
// ---------------------------------------------------------------------------

fn build_zip(files: &[(String, PathBuf)], destination: &Path) -> io::Result<()> {
    use std::io::Write;

    let file = std::fs::File::create(destination)?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for (relative, full_path) in files {
        let name = relative.replace('\\', "/");
        let name = name.trim_start_matches('/');
        if name.is_empty() {
            continue;
        }

        writer
            .start_file(name, options)
            .map_err(|error| io::Error::new(io::ErrorKind::Other, error))?;
        let mut source = std::fs::File::open(full_path)?;
        io::copy(&mut source, &mut writer)?;
    }

    let mut file = writer
        .finish()
        .map_err(|error| io::Error::new(io::ErrorKind::Other, error))?;
    file.flush()?;
    Ok(())
}

struct DeleteOnDropStream {
    inner: Pin<Box<dyn Stream<Item = io::Result<Bytes>> + Send>>,
    path: PathBuf,
}

impl Stream for DeleteOnDropStream {
    type Item = io::Result<Bytes>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        this.inner.as_mut().poll_next(context)
    }
}

impl Drop for DeleteOnDropStream {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

struct TempFileGuard {
    path: Option<PathBuf>,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn path(&self) -> &Path {
        self.path.as_deref().unwrap_or_else(|| Path::new(""))
    }

    fn take(&mut self) -> PathBuf {
        self.path.take().unwrap_or_default()
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}
