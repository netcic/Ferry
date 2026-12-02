//! Lumin 文件服务（Rust + axum 重写，R1）。
//!
//! 语义与现有 .NET 实现对齐：网页端、认证（Cookie/CSRF/锁定）、匿名上传限流、
//! Range/ETag、ZIP、回收站、审计、存储路径与设置校验、二维码。

pub mod assets;
pub mod audit;
pub mod auth;
pub mod host;
pub mod humanize;
pub mod mime;
pub mod network;
pub mod paths;
pub mod qr;
pub mod rate_limiter;
pub mod server;
pub mod settings;
pub mod smb;
pub mod storage;
pub mod storage_path;
pub mod users;
pub mod webdav;

pub use host::ServerHost;
pub use smb::SmbHost;
