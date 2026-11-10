use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use ferry_server::auth::AuthService;
use ferry_server::server::{build_router, AppState};
use ferry_server::settings::SettingsService;

#[tokio::main]
async fn main() {
    let settings = Arc::new(SettingsService::new(None));
    settings.load();
    let current = settings.current();
    settings.ensure_directories(&current);

    let auth = Arc::new(AuthService::new(None, current.session_timeout_minutes));
    let state = AppState::new(settings.clone(), auth);
    let router = build_router(state);

    let address: IpAddr = if current.bind_address == "0.0.0.0" || current.bind_address == "*" {
        IpAddr::from([0, 0, 0, 0])
    } else {
        current
            .bind_address
            .parse()
            .unwrap_or_else(|_| IpAddr::from([0, 0, 0, 0]))
    };
    let socket = SocketAddr::new(address, current.port);

    let listener = tokio::net::TcpListener::bind(socket)
        .await
        .unwrap_or_else(|error| panic!("无法监听 {socket}：{error}"));

    println!(
        "Ferry server listening on http://127.0.0.1:{} (存储根：{})",
        current.port, current.storage_root
    );

    if let Err(error) = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    {
        eprintln!("服务异常退出：{error}");
    }
}
