//! 内嵌网页端资源（与 `src/Ferry.Server/wwwroot` 保持字节一致）。

pub const INDEX_HTML: &str = include_str!("../assets/index.html");
pub const APP_CSS: &str = include_str!("../assets/app.css");
pub const APP_JS: &str = include_str!("../assets/app.js");

pub const INDEX_HTML_TYPE: &str = "text/html; charset=utf-8";
pub const APP_CSS_TYPE: &str = "text/css; charset=utf-8";
pub const APP_JS_TYPE: &str = "text/javascript; charset=utf-8";
