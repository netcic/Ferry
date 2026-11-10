use std::path::Path;

/// 与 `src/Ferry.Server/MimeTypes.cs` 对齐的扩展名映射。
pub fn for_name(name: &str) -> &'static str {
    let extension = Path::new(name)
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    match extension.as_str() {
        "txt" | "log" | "md" | "csv" | "ini" => "text/plain",
        "json" => "application/json",
        "xml" => "application/xml",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" => "video/ogg",
        "mov" => "video/quicktime",
        "zip" => "application/zip",
        "7z" => "application/x-7z-compressed",
        "rar" => "application/vnd.rar",
        "gz" => "application/gzip",
        "exe" => "application/octet-stream",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    }
}

/// 仅安全类型允许预览；危险类型返回空串（与 .NET `MimeTypes.ForPreview` 一致）。
pub fn for_preview(mime: &str) -> String {
    if mime == "application/pdf" {
        return mime.to_string();
    }

    if mime.starts_with("image/") && mime != "image/svg+xml" {
        return mime.to_string();
    }

    if mime.starts_with("audio/") || mime.starts_with("video/") {
        return mime.to_string();
    }

    if mime == "text/plain" {
        return "text/plain; charset=utf-8".to_string();
    }

    String::new()
}

/// 与 .NET 相同：危险类型下载时降级为 octet-stream。
pub fn for_download(mime: &str) -> String {
    match mime {
        "text/html" | "application/xhtml+xml" | "image/svg+xml" | "application/xml"
        | "text/xml" | "text/css" | "text/javascript" | "application/javascript" => {
            "application/octet-stream".to_string()
        }
        _ => mime.to_string(),
    }
}
