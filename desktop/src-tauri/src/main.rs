//! Ferry（飞递）桌面端（Tauri 2）：进程内嵌 HTTP/WebDAV 与 SMB 文件服务。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod state;

use std::sync::Arc;

use ferry_server::settings::SettingsService;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, RunEvent, WindowEvent};

use state::DesktopState;

fn main() {
    let settings = Arc::new(SettingsService::new(None));
    settings.load();
    settings.ensure_directories(&settings.current());
    let desktop = DesktopState::new(settings);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main(app);
        }))
        .manage(desktop)
        .setup(|app| {
            let state = app.state::<DesktopState>().inner().clone();
            tauri::async_runtime::spawn(async move {
                commands::start_services(&state).await;
            });

            let show = MenuItem::with_id(app, "show", "显示主界面", true, None::<&str>)?;
            let web = MenuItem::with_id(app, "web", "打开网页", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &web, &quit])?;

            let mut builder = TrayIconBuilder::with_id("ferry-tray")
                .tooltip("飞递局域网文件服务")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => focus_main(app),
                    "web" => {
                        let state = app.state::<DesktopState>();
                        let _ = commands::open_web(state);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            let tray = builder.build(app)?;
            // 托盘图标需要与进程同寿命，交给运行中的管理器持有。
            std::mem::forget(tray);

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize = window
                    .app_handle()
                    .state::<DesktopState>()
                    .settings
                    .current()
                    .minimize_to_tray;
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::service_status,
            commands::service_start,
            commands::service_stop,
            commands::service_restart,
            commands::service_probe,
            commands::smb_start,
            commands::smb_stop,
            commands::settings_get,
            commands::settings_save,
            commands::network_interfaces,
            commands::storage_stats,
            commands::qr_code,
            commands::open_web,
            commands::open_path,
            commands::window_minimize,
            commands::window_hide,
            commands::window_toggle_maximize,
            commands::window_is_maximized,
            commands::window_start_dragging,
        ])
        .build(tauri::generate_context!())
        .expect("飞递启动失败");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { .. } = event {
            let state = app_handle.state::<DesktopState>().inner().clone();
            tauri::async_runtime::block_on(async move {
                commands::stop_services(&state).await;
            });
        }
    });
}

fn focus_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
