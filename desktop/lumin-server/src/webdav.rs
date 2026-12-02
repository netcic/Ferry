//! WebDAV 文件服务：挂载在 HTTP 服务的 `/dav` 路径下，共享整个存储目录。
//!
//! 支持 OPTIONS / PROPFIND / GET / HEAD / PUT / DELETE / MKCOL / MOVE / COPY
//! / LOCK / UNLOCK / PROPPATCH，可直接被 Windows 资源管理器、macOS Finder
//! 与 RaiDrive 等客户端映射为网络驱动器。

use std::path::Path;
use std::time::SystemTime;

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;

use crate::mime;
use crate::server::AppState;
use crate::storage_path;

const PREFIX: &str = "/dav";
/// href 只需转义会破坏 URL/XML 的字符，保留 `-` `.` `_` `~` 等可读字符。
const HREF_ENCODE_SET: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'\'')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}')
    .add(b'|')
    .add(b'\\')
    .add(b'^')
    .add(b'[')
    .add(b']');
const ALLOW: &str = "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, MKCOL, COPY, MOVE, LOCK, UNLOCK";

/// 在 `server.rs` 中直接注册 `/dav`、`/dav/` 与 `/dav/{*path}` 三条路由。
pub async fn handle(
    State(state): State<AppState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if !state.settings.current().webdav_enabled {
        return text(StatusCode::NOT_FOUND, "WebDAV 服务未启用");
    }

    let relative = decode_relative(uri.path());
    match method.as_str() {
        "OPTIONS" => options(),
        "PROPFIND" => propfind(&state, &relative, &headers),
        "PROPPATCH" => prop_patch(&relative),
        "GET" => read_file(&state, &relative, false).await,
        "HEAD" => read_file(&state, &relative, true).await,
        "PUT" => write_file(&state, &relative, body).await,
        "DELETE" => delete(&state, &relative),
        "MKCOL" => make_collection(&state, &relative),
        "MOVE" => move_or_copy(&state, &relative, &headers, true),
        "COPY" => move_or_copy(&state, &relative, &headers, false),
        "LOCK" => lock_response(&relative),
        "UNLOCK" => StatusCode::NO_CONTENT.into_response(),
        _ => text(StatusCode::METHOD_NOT_ALLOWED, "不支持的 WebDAV 方法"),
    }
}

// ---------------------------------------------------------------------------
// 方法实现
// ---------------------------------------------------------------------------

fn options() -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header("DAV", "1, 2")
        .header("MS-Author-Via", "DAV")
        .header(header::ALLOW, ALLOW)
        .header(header::CONTENT_LENGTH, "0")
        .body(Body::empty())
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn propfind(state: &AppState, relative: &str, headers: &HeaderMap) -> Response {
    let resolved = match resolve(state, relative) {
        Ok(value) => value,
        Err(response) => return response,
    };

    let metadata = match std::fs::symlink_metadata(&resolved.full_path) {
        Ok(value) => value,
        Err(_) => return text(StatusCode::NOT_FOUND, "资源不存在"),
    };
    if metadata.file_type().is_symlink() {
        return text(StatusCode::FORBIDDEN, "不允许访问符号链接");
    }

    let depth = headers
        .get("depth")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("1");

    let mut entries = vec![(resolved.relative_path.clone(), metadata)];
    if entries[0].1.is_dir() && depth != "0" {
        if let Ok(directory) = std::fs::read_dir(&resolved.full_path) {
            for item in directory.flatten() {
                let name = item.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let Ok(file_type) = item.file_type() else {
                    continue;
                };
                if file_type.is_symlink() {
                    continue;
                }
                let Ok(metadata) = item.metadata() else {
                    continue;
                };
                entries.push((join_relative(&resolved.relative_path, &name), metadata));
            }
        }
    }

    let body = entries
        .iter()
        .map(|(path, metadata)| prop_entry(path, metadata))
        .collect::<String>();

    xml_response(format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\">{body}</D:multistatus>"
    ))
}

fn prop_patch(relative: &str) -> Response {
    let href = escape(&href_for(relative));
    xml_response(format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\">\
         <D:response><D:href>{href}</D:href><D:propstat><D:prop/>\
         <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>"
    ))
}

async fn read_file(state: &AppState, relative: &str, head_only: bool) -> Response {
    let resolved = match resolve(state, relative) {
        Ok(value) => value,
        Err(response) => return response,
    };

    let metadata = match std::fs::metadata(&resolved.full_path) {
        Ok(value) => value,
        Err(_) => return text(StatusCode::NOT_FOUND, "文件不存在"),
    };
    if metadata.is_dir() {
        return text(StatusCode::METHOD_NOT_ALLOWED, "目标是目录");
    }

    let name = resolved
        .full_path
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();

    let body = if head_only {
        Body::empty()
    } else {
        match tokio::fs::File::open(&resolved.full_path).await {
            Ok(file) => Body::from_stream(ReaderStream::new(file)),
            Err(_) => return text(StatusCode::NOT_FOUND, "文件不存在"),
        }
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime::for_name(&name))
        .header(header::CONTENT_LENGTH, metadata.len())
        .header(header::LAST_MODIFIED, http_date(metadata.modified().ok()))
        .header(header::ACCEPT_RANGES, "bytes")
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn write_file(state: &AppState, relative: &str, body: Body) -> Response {
    if relative.is_empty() {
        return text(StatusCode::METHOD_NOT_ALLOWED, "不能向共享根目录写入文件");
    }

    let resolved = match resolve(state, relative) {
        Ok(value) => value,
        Err(response) => return response,
    };
    if resolved.full_path.is_dir() {
        return text(StatusCode::METHOD_NOT_ALLOWED, "目标是目录");
    }

    if let Some(parent) = resolved.full_path.parent() {
        if tokio::fs::create_dir_all(parent).await.is_err() {
            return text(StatusCode::CONFLICT, "无法创建上级目录");
        }
    }

    let existed = resolved.full_path.exists();
    let mut file = match tokio::fs::File::create(&resolved.full_path).await {
        Ok(value) => value,
        Err(error) => return text(StatusCode::INTERNAL_SERVER_ERROR, &format!("写入失败：{error}")),
    };

    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let Ok(bytes) = chunk else {
            return text(StatusCode::BAD_REQUEST, "上传数据中断");
        };
        if file.write_all(&bytes).await.is_err() {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "写入文件失败");
        }
    }

    if file.flush().await.is_err() {
        return text(StatusCode::INTERNAL_SERVER_ERROR, "写入文件失败");
    }
    drop(file);

    if existed {
        StatusCode::NO_CONTENT.into_response()
    } else {
        StatusCode::CREATED.into_response()
    }
}

fn delete(state: &AppState, relative: &str) -> Response {
    if relative.is_empty() {
        return text(StatusCode::FORBIDDEN, "不能删除共享根目录");
    }

    let resolved = match resolve(state, relative) {
        Ok(value) => value,
        Err(response) => return response,
    };

    let metadata = match std::fs::symlink_metadata(&resolved.full_path) {
        Ok(value) => value,
        Err(_) => return text(StatusCode::NOT_FOUND, "资源不存在"),
    };

    let result = if metadata.is_dir() {
        std::fs::remove_dir_all(&resolved.full_path)
    } else {
        std::fs::remove_file(&resolved.full_path)
    };

    match result {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => text(StatusCode::INTERNAL_SERVER_ERROR, &format!("删除失败：{error}")),
    }
}

fn make_collection(state: &AppState, relative: &str) -> Response {
    if relative.is_empty() {
        return text(StatusCode::METHOD_NOT_ALLOWED, "共享根目录已存在");
    }

    let resolved = match resolve(state, relative) {
        Ok(value) => value,
        Err(response) => return response,
    };

    if resolved.full_path.exists() {
        return text(StatusCode::METHOD_NOT_ALLOWED, "资源已存在");
    }

    match std::fs::create_dir_all(&resolved.full_path) {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(error) => text(StatusCode::CONFLICT, &format!("创建目录失败：{error}")),
    }
}

fn move_or_copy(state: &AppState, relative: &str, headers: &HeaderMap, is_move: bool) -> Response {
    if relative.is_empty() {
        return text(StatusCode::FORBIDDEN, "不能移动共享根目录");
    }

    let source = match resolve(state, relative) {
        Ok(value) => value,
        Err(response) => return response,
    };
    if !source.full_path.exists() {
        return text(StatusCode::NOT_FOUND, "资源不存在");
    }

    let destination_raw = headers
        .get("destination")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if destination_raw.is_empty() {
        return text(StatusCode::BAD_REQUEST, "缺少 Destination 头");
    }

    let destination_path = if destination_raw.starts_with("http://")
        || destination_raw.starts_with("https://")
    {
        match url::Url::parse(destination_raw) {
            Ok(parsed) => parsed.path().to_string(),
            Err(_) => return text(StatusCode::BAD_REQUEST, "Destination 无效"),
        }
    } else {
        destination_raw.to_string()
    };

    if !destination_path.starts_with(PREFIX) {
        return text(StatusCode::BAD_GATEWAY, "Destination 不在共享路径内");
    }

    let destination_relative = decode_relative(&destination_path);
    if destination_relative.is_empty() {
        return text(StatusCode::FORBIDDEN, "不能覆盖共享根目录");
    }

    let destination = match resolve(state, &destination_relative) {
        Ok(value) => value,
        Err(response) => return response,
    };

    let overwrite = headers
        .get("overwrite")
        .and_then(|value| value.to_str().ok())
        .map(|value| !value.eq_ignore_ascii_case("F"))
        .unwrap_or(true);

    let existed = destination.full_path.exists();
    if existed {
        if !overwrite {
            return text(StatusCode::PRECONDITION_FAILED, "目标已存在且禁止覆盖");
        }
        let cleanup = if destination.full_path.is_dir() {
            std::fs::remove_dir_all(&destination.full_path)
        } else {
            std::fs::remove_file(&destination.full_path)
        };
        if cleanup.is_err() {
            return text(StatusCode::CONFLICT, "无法覆盖目标资源");
        }
    }

    let result = if is_move {
        std::fs::rename(&source.full_path, &destination.full_path).or_else(|_| {
            copy_recursive(&source.full_path, &destination.full_path)
                .and_then(|_| remove_source(&source.full_path))
        })
    } else {
        copy_recursive(&source.full_path, &destination.full_path)
    };

    match result {
        Ok(()) => {
            if existed {
                StatusCode::NO_CONTENT.into_response()
            } else {
                StatusCode::CREATED.into_response()
            }
        }
        Err(error) => text(StatusCode::INTERNAL_SERVER_ERROR, &format!("操作失败：{error}")),
    }
}

fn lock_response(relative: &str) -> Response {
    let token = format!(
        "opaquelocktoken:{:016x}-{:016x}",
        rand::random::<u64>(),
        rand::random::<u64>()
    );
    let href = escape(&href_for(relative));

    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <D:prop xmlns:D=\"DAV:\"><D:lockdiscovery><D:activelock>\
         <D:locktype><D:write/></D:locktype>\
         <D:lockscope><D:exclusive/></D:lockscope>\
         <D:depth>infinity</D:depth><D:timeout>Second-3600</D:timeout>\
         <D:locktoken><D:href>{token}</D:href></D:locktoken>\
         <D:lockroot><D:href>{href}</D:href></D:lockroot>\
         </D:activelock></D:lockdiscovery></D:prop>"
    );

    Response::builder()
        .status(StatusCode::OK)
        .header("Lock-Token", format!("<{token}>"))
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

// ---------------------------------------------------------------------------
// 路径与响应工具
// ---------------------------------------------------------------------------

fn resolve(state: &AppState, relative: &str) -> Result<storage_path::PathResult, Response> {
    // WebDAV 仅暴露公共区，避免匿名挂载泄露用户私有区。
    let root = state.settings.current().public_root_path();
    storage_path::resolve(&root, Some(relative))
        .map_err(|error| text(StatusCode::BAD_REQUEST, &error))
}

fn decode_relative(path: &str) -> String {
    let trimmed = path
        .strip_prefix(PREFIX)
        .unwrap_or(path)
        .trim_start_matches('/');
    let decoded = percent_encoding::percent_decode_str(trimmed).decode_utf8_lossy();
    storage_path::normalize(Some(decoded.as_ref()))
}

fn join_relative(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

fn href_for(relative: &str) -> String {
    if relative.is_empty() {
        return format!("{PREFIX}/");
    }

    let encoded = relative
        .split('/')
        .map(|segment| {
            percent_encoding::utf8_percent_encode(segment, HREF_ENCODE_SET).to_string()
        })
        .collect::<Vec<_>>()
        .join("/");

    format!("{PREFIX}/{encoded}")
}

fn prop_entry(relative: &str, metadata: &std::fs::Metadata) -> String {
    let is_dir = metadata.is_dir();
    let name = relative.rsplit('/').next().unwrap_or(relative);
    let display = if relative.is_empty() { "/" } else { name };

    format!(
        "<D:response><D:href>{}</D:href><D:propstat><D:prop>\
         <D:displayname>{}</D:displayname>\
         <D:resourcetype>{}</D:resourcetype>\
         <D:getcontentlength>{}</D:getcontentlength>\
         <D:getlastmodified>{}</D:getlastmodified>\
         <D:getcontenttype>{}</D:getcontenttype>\
         </D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
        escape(&href_for(relative)),
        escape(display),
        if is_dir { "<D:collection/>" } else { "" },
        if is_dir { 0 } else { metadata.len() },
        http_date(metadata.modified().ok()),
        escape(if is_dir {
            ""
        } else {
            mime::for_name(name)
        })
    )
}

fn http_date(time: Option<SystemTime>) -> String {
    let datetime: DateTime<Utc> = time.unwrap_or(SystemTime::UNIX_EPOCH).into();
    datetime.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}

fn xml_response(body: String) -> Response {
    Response::builder()
        .status(StatusCode::MULTI_STATUS)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn text(code: StatusCode, message: &str) -> Response {
    (code, message.to_string()).into_response()
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn copy_recursive(source: &Path, destination: &Path) -> std::io::Result<()> {
    if source.is_dir() {
        std::fs::create_dir_all(destination)?;
        for item in std::fs::read_dir(source)? {
            let item = item?;
            copy_recursive(&item.path(), &destination.join(item.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(source, destination).map(|_| ())
    }
}

fn remove_source(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}
