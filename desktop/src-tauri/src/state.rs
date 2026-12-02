//! 桌面端共享状态：配置、HTTP/WebDAV 文件服务与 SMB 共享。

use std::sync::Arc;

use lumin_server::settings::{Settings, SettingsService};
use lumin_server::{ServerHost, SmbHost};
use tokio::sync::Mutex as AsyncMutex;

#[derive(Default)]
pub struct Runtime {
    pub server: Option<ServerHost>,
    pub server_error: Option<String>,
    pub smb: Option<SmbHost>,
    pub smb_error: Option<String>,
}

#[derive(Clone)]
pub struct DesktopState {
    pub settings: Arc<SettingsService>,
    pub runtime: Arc<AsyncMutex<Runtime>>,
}

impl DesktopState {
    pub fn new(settings: Arc<SettingsService>) -> Self {
        Self {
            settings,
            runtime: Arc::new(AsyncMutex::new(Runtime::default())),
        }
    }
}

/// HTTP/WebDAV 侧需要重启服务的配置变化。
pub fn server_config_changed(left: &Settings, right: &Settings) -> bool {
    left.port != right.port
        || left.bind_address != right.bind_address
        || left.storage_root != right.storage_root
        || left.session_timeout_minutes != right.session_timeout_minutes
        || left.webdav_enabled != right.webdav_enabled
}

/// SMB 共享需要重启的配置变化。
pub fn smb_config_changed(left: &Settings, right: &Settings) -> bool {
    left.smb_enabled != right.smb_enabled
        || left.smb_port != right.smb_port
        || left.smb_share_name != right.smb_share_name
        || left.storage_root != right.storage_root
}
