//! 进程内 HTTP 服务生命周期（桌面端壳共用）。
//!
//! 与独立 `lumin-server` 可执行文件行为一致：读取当前设置、监听 IPC 地址，
//! 但由调用方控制启停，并可直接访问 [`AppState`] 做本机管理操作。

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::auth::AuthService;
use crate::server::{build_router, AppState};
use crate::settings::{Settings, SettingsService};

pub struct ServerHost {
    settings: Arc<SettingsService>,
    auth: Arc<AuthService>,
    state: AppState,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<()>>,
    bound_port: u16,
    last_error: Option<String>,
}

impl ServerHost {
    pub fn new(settings: Arc<SettingsService>) -> Self {
        let current = settings.current();
        let auth = Arc::new(AuthService::new(None, current.session_timeout_minutes));
        let state = AppState::new(settings.clone(), auth.clone());
        let bound_port = current.port;

        Self {
            settings,
            auth,
            state,
            shutdown: None,
            task: None,
            bound_port,
            last_error: None,
        }
    }

    pub fn settings(&self) -> Arc<SettingsService> {
        self.settings.clone()
    }

    pub fn auth(&self) -> Arc<AuthService> {
        self.auth.clone()
    }

    pub fn state(&self) -> AppState {
        self.state.clone()
    }

    pub fn is_running(&self) -> bool {
        self.task.is_some()
    }

    pub fn bound_port(&self) -> u16 {
        self.bound_port
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub async fn start(&mut self) -> Result<(), String> {
        if self.task.is_some() {
            return Ok(());
        }

        let settings: Settings = self.settings.current();
        self.settings.ensure_directories(&settings);

        let address = resolve_bind_address(&settings.bind_address)?;
        let listener = TcpListener::bind(SocketAddr::new(address, settings.port))
            .await
            .map_err(|error| format!("文件服务端口 {} 绑定失败：{error}", settings.port))?;

        self.bound_port = listener
            .local_addr()
            .map_err(|error| format!("读取文件服务监听地址失败：{error}"))?
            .port();

        let app = build_router(self.state.clone())
            .into_make_service_with_connect_info::<SocketAddr>();
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = shutdown_rx.await;
                })
                .await;
        });

        self.shutdown = Some(shutdown_tx);
        self.task = Some(task);
        self.last_error = None;
        Ok(())
    }

    pub async fn stop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }

        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

impl Drop for ServerHost {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
    }
}

fn resolve_bind_address(value: &str) -> Result<IpAddr, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "0.0.0.0" || trimmed == "*" {
        return Ok(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    }

    trimmed
        .parse::<IpAddr>()
        .map_err(|_| format!("文件服务绑定地址无效：{trimmed}"))
}
