pub mod collectors;
pub mod commands;
pub mod models;
pub mod network;
pub mod pipeline;
pub mod scheduler;
pub mod storage;

use crate::scheduler::{spawn_background_scheduler, trigger_pipeline_execution, AppState};
use crate::storage::db::Database;
use std::sync::Arc;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_notification::NotificationExt;

fn init_file_logging(data_dir: &std::path::Path) {
    let log_path = data_dir.join("ai-pulse.log");
    // Simple log rotation: truncate if log exceeds 2 MB
    if let Ok(meta) = std::fs::metadata(&log_path) {
        if meta.len() > 2 * 1024 * 1024 {
            let _ = std::fs::write(&log_path, b"");
        }
    }
    if let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
    {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(file))
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
            )
            .try_init();
    } else {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
            )
            .try_init();
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn setup_system_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "打开 AI Pulse", true, None::<&str>)?;
    let run_item = MenuItem::with_id(app, "run_now", "立即生成今日简报", true, None::<&str>)?;
    let test_toast = MenuItem::with_id(app, "test_toast", "发送测试通知", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 AI Pulse", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_item, &run_item, &test_toast, &sep1, &quit_item])?;

    let icon_bytes = include_bytes!("../icons/32x32.png");
    let icon = Image::from_bytes(icon_bytes)?;

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("AI Pulse · 每日 AI 情报")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "run_now" => {
                show_main_window(app);
                let state = app.state::<AppState>();
                let app_clone = app.clone();
                let db = Arc::clone(&state.db);
                let is_running = Arc::clone(&state.is_running);
                let cancel_flag = Arc::clone(&state.cancel_flag);
                tauri::async_runtime::spawn(async move {
                    let _ = trigger_pipeline_execution(
                        app_clone,
                        db,
                        is_running,
                        cancel_flag,
                        "manual",
                        None,
                        true,
                    )
                    .await;
                });
            }
            "test_toast" => {
                let _ = app
                    .notification()
                    .builder()
                    .title("AI Pulse · 托盘运行中")
                    .body("每日 AI 情报推送服务已就绪。")
                    .show();
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data directory");
            let _ = std::fs::create_dir_all(&data_dir);
            init_file_logging(&data_dir);
            let db_path = data_dir.join("data.db");
            let db = Arc::new(Database::open(&db_path).expect("Failed to open SQLite database"));

            let state = AppState::new(Arc::clone(&db));
            let is_running = Arc::clone(&state.is_running);
            let cancel_flag = Arc::clone(&state.cancel_flag);
            let last_manual_finished_at = Arc::clone(&state.last_manual_finished_at);
            app.manage(state);

            setup_system_tray(app.handle())?;

            // If launched via Windows autostart with --minimized, stay silently in system tray
            let args: Vec<String> = std::env::args().collect();
            if args.iter().any(|a| a == "--minimized") {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            spawn_background_scheduler(
                app.handle().clone(),
                db,
                is_running,
                cancel_flag,
                last_manual_finished_at,
            );
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let close_to_tray = state
                    .db
                    .get_settings()
                    .map(|s| s.close_to_tray)
                    .unwrap_or(true);
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::save_api_key,
            commands::clear_api_key,
            commands::test_llm_connection,
            commands::test_network_connectivity,
            commands::list_sources,
            commands::upsert_source,
            commands::toggle_source,
            commands::delete_source,
            commands::restore_preset_sources,
            commands::test_source,
            commands::get_briefing_by_date,
            commands::get_latest_briefing,
            commands::list_briefing_dates,
            commands::search_events,
            commands::mark_event_read,
            commands::mark_all_read_for_date,
            commands::toggle_event_star,
            commands::export_briefing_markdown,
            commands::save_briefing_markdown_file,
            commands::run_daily_pipeline,
            commands::cancel_pipeline,
            commands::is_pipeline_running,
            commands::get_pipeline_runs,
            commands::send_test_notification,
            commands::open_external_url,
            commands::open_data_directory,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Pulse");
}
