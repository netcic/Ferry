//! 桌面端 Tauri 命令：文件服务（HTTP/WebDAV）、SMB 共享、设置与窗口控制。

use std::time::Duration;

use lumin_server::network;
use lumin_server::settings::Settings;
use lumin_server::storage::StorageService;
use lumin_server::{ServerHost, SmbHost};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::state::{server_config_changed, smb_config_changed, DesktopState, Runtime};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub running: bool,
    pub port: u16,
    pub url: String,
    pub webdav_url: String,
    pub webdav_enabled: bool,
    pub lan_urls: Vec<String>,
    pub version: String,
    pub server_error: Option<String>,
    pub smb_running: bool,
    pub smb_port: u16,
    pub smb_share: String,
    pub smb_enabled: bool,
    pub smb_error: Option<String>,
}

/// 局域网地址列表：选中的网卡地址排在首位，作为主局域网地址。
fn preferred_lan_addresses(preferred: &str) -> Vec<String> {
    let mut addresses = network::lan_addresses();
    let preferred = preferred.trim();
    if !preferred.is_empty() {
        if let Some(index) = addresses.iter().position(|address| address == preferred) {
            let chosen = addresses.remove(index);
            addresses.insert(0, chosen);
        }
    }
    addresses
}

fn build_status(state: &DesktopState, runtime: &Runtime) -> ServiceStatus {
    let settings = state.settings.current();
    let port = runtime
        .server
        .as_ref()
        .map(|host| host.bound_port())
        .unwrap_or(settings.port);
    let running = runtime
        .server
        .as_ref()
        .map(|host| host.is_running())
        .unwrap_or(false);

    let smb_running = runtime
        .smb
        .as_ref()
        .map(|host| host.is_running())
        .unwrap_or(false);
    let smb_port = runtime
        .smb
        .as_ref()
        .map(|host| host.port())
        .unwrap_or(settings.smb_port);

    ServiceStatus {
        running,
        port,
        url: format!("http://127.0.0.1:{port}"),
        webdav_url: format!("http://127.0.0.1:{port}/dav"),
        webdav_enabled: settings.webdav_enabled,
        lan_urls: preferred_lan_addresses(&settings.lan_address)
            .into_iter()
            .map(|address| format!("http://{address}:{port}"))
            .collect(),
        version: lumin_server::server::VERSION.to_string(),
        server_error: runtime.server_error.clone(),
        smb_running,
        smb_port,
        smb_share: runtime
            .smb
            .as_ref()
            .map(|host| host.share_name().to_string())
            .unwrap_or_else(|| settings.smb_share_name.clone()),
        smb_enabled: settings.smb_enabled,
        smb_error: runtime.smb_error.clone(),
    }
}

async fn ensure_server(state: &DesktopState, runtime: &mut Runtime) -> Result<(), String> {
    if let Some(host) = runtime.server.as_ref() {
        if host.is_running() {
            return Ok(());
        }
    }

    let mut host = ServerHost::new(state.settings.clone());
    match host.start().await {
        Ok(()) => {
            runtime.server = Some(host);
            runtime.server_error = None;
            Ok(())
        }
        Err(error) => {
            runtime.server_error = Some(error.clone());
            Err(error)
        }
    }
}

async fn stop_server(runtime: &mut Runtime) {
    if let Some(mut host) = runtime.server.take() {
        host.stop().await;
    }
}

async fn ensure_smb(state: &DesktopState, runtime: &mut Runtime) -> Result<(), String> {
    let settings = state.settings.current();
    if !settings.smb_enabled {
        stop_smb(runtime).await;
        return Ok(());
    }

    if let Some(host) = runtime.smb.as_ref() {
        if host.is_running()
            && host.port() == settings.smb_port
            && host.share_name() == settings.smb_share_name
        {
            return Ok(());
        }
    }

    stop_smb(runtime).await;

    match SmbHost::start(
        // SMB 仅共享公共区，避免匿名挂载泄露用户私有区。
        settings.public_root_path(),
        settings.smb_share_name.clone(),
        settings.smb_port,
    )
    .await
    {
        Ok(host) => {
            runtime.smb = Some(host);
            runtime.smb_error = None;
            Ok(())
        }
        Err(error) => {
            runtime.smb_error = Some(error.clone());
            Err(error)
        }
    }
}

async fn stop_smb(runtime: &mut Runtime) {
    if let Some(mut host) = runtime.smb.take() {
        host.stop().await;
    }
}

// ---------------------------------------------------------------------------
// 服务状态与启停
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn service_status(state: State<'_, DesktopState>) -> Result<ServiceStatus, String> {
    let state = state.inner().clone();
    let runtime = state.runtime.lock().await;
    Ok(build_status(&state, &runtime))
}

#[tauri::command]
pub async fn service_start(state: State<'_, DesktopState>) -> Result<ServiceStatus, String> {
    let state = state.inner().clone();
    let mut runtime = state.runtime.lock().await;
    ensure_server(&state, &mut runtime).await?;
    ensure_smb(&state, &mut runtime).await.ok();
    Ok(build_status(&state, &runtime))
}

#[tauri::command]
pub async fn service_stop(state: State<'_, DesktopState>) -> Result<ServiceStatus, String> {
    let state = state.inner().clone();
    let mut runtime = state.runtime.lock().await;
    stop_smb(&mut runtime).await;
    stop_server(&mut runtime).await;
    Ok(build_status(&state, &runtime))
}

#[tauri::command]
pub async fn service_restart(state: State<'_, DesktopState>) -> Result<ServiceStatus, String> {
    let state = state.inner().clone();
    let mut runtime = state.runtime.lock().await;
    stop_server(&mut runtime).await;
    ensure_server(&state, &mut runtime).await?;
    stop_smb(&mut runtime).await;
    ensure_smb(&state, &mut runtime).await.ok();
    Ok(build_status(&state, &runtime))
}

#[tauri::command]
pub async fn smb_start(state: State<'_, DesktopState>) -> Result<ServiceStatus, String> {
    let state = state.inner().clone();
    let mut settings = state.settings.current();
    settings.smb_enabled = true;
    state
        .settings
        .save(&settings)
        .map_err(|error| format!("保存设置失败：{error}"))?;

    let mut runtime = state.runtime.lock().await;
    ensure_smb(&state, &mut runtime).await?;
    Ok(build_status(&state, &runtime))
}

#[tauri::command]
pub async fn smb_stop(state: State<'_, DesktopState>) -> Result<ServiceStatus, String> {
    let state = state.inner().clone();
    let mut settings = state.settings.current();
    settings.smb_enabled = false;
    state
        .settings
        .save(&settings)
        .map_err(|error| format!("保存设置失败：{error}"))?;

    let mut runtime = state.runtime.lock().await;
    stop_smb(&mut runtime).await;
    runtime.smb_error = None;
    Ok(build_status(&state, &runtime))
}

// ---------------------------------------------------------------------------
// 设置与存储
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn settings_get(state: State<'_, DesktopState>) -> Settings {
    state.settings.current()
}

/// 可选的管理网卡列表（网卡名 + 局域网 IPv4 地址），供服务设置页选择主地址。
#[tauri::command]
pub fn network_interfaces() -> Vec<network::LanInterface> {
    network::lan_interfaces()
}

#[tauri::command]
pub async fn settings_save(
    state: State<'_, DesktopState>,
    settings: Settings,
) -> Result<ServiceStatus, String> {
    let state = state.inner().clone();
    let before = state.settings.current();
    state
        .settings
        .save(&settings)
        .map_err(|error| format!("保存设置失败：{error}"))?;
    let after = state.settings.current();

    let mut runtime = state.runtime.lock().await;
    if runtime.server.is_some() && server_config_changed(&before, &after) {
        stop_server(&mut runtime).await;
        ensure_server(&state, &mut runtime).await?;
    }
    if smb_config_changed(&before, &after) {
        stop_smb(&mut runtime).await;
        ensure_smb(&state, &mut runtime).await.ok();
    }

    Ok(build_status(&state, &runtime))
}

#[tauri::command]
pub async fn storage_stats(state: State<'_, DesktopState>) -> Result<serde_json::Value, String> {
    let state = state.inner().clone();
    let runtime = state.runtime.lock().await;
    let stats = match runtime.server.as_ref() {
        Some(host) => host.state().storage.stats(),
        None => StorageService::new(state.settings.clone()).stats(),
    };
    let settings = state.settings.current();

    Ok(serde_json::json!({
        "usedBytes": stats.used_bytes,
        "freeBytes": stats.free_bytes,
        "totalBytes": stats.total_bytes,
        "diskUsedBytes": stats.disk_used_bytes,
        "storageRoot": settings.storage_root,
        "publicRoot": settings.public_root_path().to_string_lossy(),
        "shareRoot": settings.share_root_path().to_string_lossy(),
    }))
}

#[tauri::command]
pub fn qr_code(state: State<'_, DesktopState>, url: Option<String>) -> Result<String, String> {
    let settings = state.settings.current();
    let target = url
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| format!("http://127.0.0.1:{}", settings.port));
    lumin_server::qr::data_url(&target)
}

#[tauri::command]
pub fn open_web(state: State<'_, DesktopState>) -> Result<(), String> {
    let settings = state.settings.current();
    open_target(&format!("http://127.0.0.1:{}", settings.port))
}

#[tauri::command]
pub fn open_path(path: String) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("路径不能为空".to_string());
    }
    open_target(&path)
}

/// 弹出系统目录选择对话框，返回所选目录路径；取消返回 None。
#[tauri::command]
pub fn pick_folder(start_dir: Option<String>) -> Option<String> {
    let mut dialog = rfd::FileDialog::new().set_title("选择存储目录");
    if let Some(dir) = start_dir {
        if std::path::Path::new(&dir).is_dir() {
            dialog = dialog.set_directory(&dir);
        }
    }
    dialog.pick_folder().map(|p| p.display().to_string())
}

fn open_target(path: &str) -> Result<(), String> {
    let mut command = std::process::Command::new("cmd");
    command.args(["/C", "start", "", path]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("打开失败：{error}"))
}

// ---------------------------------------------------------------------------
// 窗口控制（无标题栏自绘）
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn window_minimize(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
}

#[tauri::command]
pub fn window_hide(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

/// 在最大化与还原之间切换，返回切换后的最大化状态。
#[tauri::command]
pub fn window_toggle_maximize(app: AppHandle) -> Result<bool, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "未找到主窗口".to_string())?;
    let maximized = window.is_maximized().map_err(|error| error.to_string())?;
    if maximized {
        window.unmaximize().map_err(|error| error.to_string())?;
    } else {
        window.maximize().map_err(|error| error.to_string())?;
    }
    Ok(!maximized)
}

/// 查询主窗口是否处于最大化，供前端同步标题栏图标。
#[tauri::command]
pub fn window_is_maximized(app: AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|window| window.is_maximized().ok())
        .unwrap_or(false)
}

/// 由前端在自绘标题栏的 mousedown 中调用，交给系统完成窗口拖动。
#[tauri::command]
pub fn window_start_dragging(app: AppHandle) -> Result<(), String> {
    app.get_webview_window("main")
        .ok_or_else(|| "未找到主窗口".to_string())?
        .start_dragging()
        .map_err(|error| error.to_string())
}

/// 让前端验证本地服务确实在监听（直连健康检查，带短超时）。
#[tauri::command]
pub async fn service_probe(port: u16) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::{Read, Write};
        use std::net::TcpStream;

        let Ok(mut stream) = TcpStream::connect_timeout(
            &format!("127.0.0.1:{port}")
                .parse()
                .unwrap_or_else(|_| "127.0.0.1:80".parse().unwrap()),
            Duration::from_millis(600),
        ) else {
            return false;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
        let request =
            "GET /api/system/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
        if stream.write_all(request.as_bytes()).is_err() {
            return false;
        }
        let mut buffer = [0u8; 256];
        matches!(stream.read(&mut buffer), Ok(count) if count > 0)
    })
    .await
    .unwrap_or(false)
}

/// 桌面端启动时调用：按当前设置拉起 HTTP/WebDAV 与 SMB。
pub async fn start_services(state: &DesktopState) {
    let mut runtime = state.runtime.lock().await;
    if let Err(error) = ensure_server(state, &mut runtime).await {
        runtime.server_error = Some(error);
    }
    if let Err(error) = ensure_smb(state, &mut runtime).await {
        runtime.smb_error = Some(error);
    }
}

pub async fn stop_services(state: &DesktopState) {
    let mut runtime = state.runtime.lock().await;
    stop_smb(&mut runtime).await;
    stop_server(&mut runtime).await;
}
