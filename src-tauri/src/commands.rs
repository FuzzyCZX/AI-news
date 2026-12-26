use crate::collectors::test_single_source;
use crate::models::{
    AppSettings, BriefingDateSummary, ConnectivityReport, DailyBriefing, LlmTestResult, NewsEvent,
    PipelineRun, SearchFilter, Source, SourceTestResult, UpsertSourceInput,
};
use crate::network::client::{build_http_client, run_connectivity_check};
use crate::pipeline::format_briefing_markdown;
use crate::pipeline::llm_client::test_llm_connection as run_llm_test;
use crate::scheduler::{trigger_pipeline_execution, AppState};
use crate::storage::secrets::{
    delete_llm_api_key, load_llm_api_key, mask_api_key, save_llm_api_key,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

fn map_err<E: std::fmt::Display>(err: E) -> String {
    format!("{:#}", err)
}

// =========================================================================
// Settings & Credentials
// =========================================================================

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let mut settings = state.db.get_settings().map_err(map_err)?;
    if let Ok(Some(key)) = load_llm_api_key() {
        settings.has_api_key = true;
        settings.api_key_hint = Some(mask_api_key(&key));
    } else {
        settings.has_api_key = false;
        settings.api_key_hint = None;
    }
    Ok(settings)
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.db.save_settings(&settings).map_err(map_err)?;

    // Sync Windows autostart registry entry
    let autolaunch = app.autolaunch();
    if settings.autostart_enabled {
        let _ = autolaunch.enable();
    } else {
        let _ = autolaunch.disable();
    }

    get_settings(state)
}

#[tauri::command]
pub fn save_api_key(state: State<'_, AppState>, api_key: String) -> Result<AppSettings, String> {
    save_llm_api_key(&api_key).map_err(map_err)?;
    get_settings(state)
}

#[tauri::command]
pub fn clear_api_key(state: State<'_, AppState>) -> Result<AppSettings, String> {
    delete_llm_api_key().map_err(map_err)?;
    get_settings(state)
}

#[tauri::command]
pub async fn test_llm_connection(
    state: State<'_, AppState>,
    override_settings: Option<AppSettings>,
    override_api_key: Option<String>,
) -> Result<LlmTestResult, String> {
    let settings = match override_settings {
        Some(s) => s,
        None => state.db.get_settings().map_err(map_err)?,
    };
    let key = match override_api_key.filter(|k| !k.trim().is_empty()) {
        Some(k) => Some(k),
        None => load_llm_api_key().unwrap_or(None),
    };
    Ok(run_llm_test(&settings, key.as_deref()).await)
}

#[tauri::command]
pub async fn test_network_connectivity(
    state: State<'_, AppState>,
    override_settings: Option<AppSettings>,
) -> Result<ConnectivityReport, String> {
    let settings = match override_settings {
        Some(s) => s,
        None => state.db.get_settings().map_err(map_err)?,
    };
    run_connectivity_check(&settings).await.map_err(map_err)
}

// =========================================================================
// Sources CRUD & Testing
// =========================================================================

#[tauri::command]
pub fn list_sources(state: State<'_, AppState>) -> Result<Vec<Source>, String> {
    state.db.list_sources().map_err(map_err)
}

#[tauri::command]
pub fn upsert_source(
    state: State<'_, AppState>,
    input: UpsertSourceInput,
) -> Result<Source, String> {
    if input.name.trim().is_empty() {
        return Err("信源名称不能为空".to_string());
    }
    if !input.url.trim().starts_with("http://") && !input.url.trim().starts_with("https://") {
        return Err("信源 URL 必须以 http:// 或 https:// 开头".to_string());
    }
    state.db.upsert_source(input).map_err(map_err)
}

#[tauri::command]
pub fn toggle_source(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    state.db.toggle_source(&id, enabled).map_err(map_err)
}

#[tauri::command]
pub fn delete_source(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.delete_source(&id).map_err(map_err)
}

#[tauri::command]
pub fn restore_preset_sources(state: State<'_, AppState>) -> Result<usize, String> {
    state.db.restore_missing_presets().map_err(map_err)
}

#[tauri::command]
pub async fn test_source(
    state: State<'_, AppState>,
    id: String,
) -> Result<SourceTestResult, String> {
    let source = state
        .db
        .get_source(&id)
        .map_err(map_err)?
        .ok_or_else(|| "未找到该信源".to_string())?;
    let settings = state.db.get_settings().map_err(map_err)?;
    let client = build_http_client(&settings, 18).map_err(map_err)?;
    let res = test_single_source(&client, &source).await;

    let now = chrono::Utc::now().to_rfc3339();
    let _ = state.db.update_source_health(
        &id,
        &now,
        if res.ok { "ok" } else { "error" },
        res.error.as_deref(),
        res.item_count,
    );
    Ok(res)
}

// =========================================================================
// Daily Briefings, Search, Bookmarks & Export
// =========================================================================

#[tauri::command]
pub fn get_briefing_by_date(
    state: State<'_, AppState>,
    date: String,
) -> Result<Option<DailyBriefing>, String> {
    state.db.get_briefing_by_date(&date).map_err(map_err)
}

#[tauri::command]
pub fn get_latest_briefing(state: State<'_, AppState>) -> Result<Option<DailyBriefing>, String> {
    state.db.get_latest_briefing().map_err(map_err)
}

#[tauri::command]
pub fn list_briefing_dates(
    state: State<'_, AppState>,
) -> Result<Vec<BriefingDateSummary>, String> {
    state.db.list_briefing_dates().map_err(map_err)
}

#[tauri::command]
pub fn search_events(
    state: State<'_, AppState>,
    filter: SearchFilter,
) -> Result<Vec<NewsEvent>, String> {
    state.db.search_events(&filter).map_err(map_err)
}

#[tauri::command]
pub fn mark_event_read(
    state: State<'_, AppState>,
    event_id: String,
    is_read: bool,
) -> Result<(), String> {
    state
        .db
        .mark_event_read(&event_id, is_read)
        .map_err(map_err)
}

#[tauri::command]
pub fn mark_all_read_for_date(state: State<'_, AppState>, date: String) -> Result<(), String> {
    state.db.mark_all_read_for_date(&date).map_err(map_err)
}

#[tauri::command]
pub fn toggle_event_star(state: State<'_, AppState>, event_id: String) -> Result<bool, String> {
    state.db.toggle_event_star(&event_id).map_err(map_err)
}

#[tauri::command]
pub fn export_briefing_markdown(
    state: State<'_, AppState>,
    date: String,
) -> Result<String, String> {
    let briefing = state
        .db
        .get_briefing_by_date(&date)
        .map_err(map_err)?
        .ok_or_else(|| format!("未找到 {} 的日报记录", date))?;
    Ok(format_briefing_markdown(&briefing))
}

#[tauri::command]
pub async fn save_briefing_markdown_file(
    app: AppHandle,
    state: State<'_, AppState>,
    date: String,
) -> Result<Option<String>, String> {
    let briefing = state
        .db
        .get_briefing_by_date(&date)
        .map_err(map_err)?
        .ok_or_else(|| format!("未找到 {} 的日报记录", date))?;
    let markdown = format_briefing_markdown(&briefing);
    let default_name = format!("AI-Pulse-{}.md", date);

    let file_path = app
        .dialog()
        .file()
        .set_title("导出每日 AI 研报 (Markdown)")
        .set_file_name(&default_name)
        .add_filter("Markdown 文件", &["md"])
        .blocking_save_file();

    if let Some(fp) = file_path {
        let path_buf = fp
            .into_path()
            .map_err(|e| format!("无效的保存路径: {}", e))?;
        std::fs::write(&path_buf, markdown).map_err(map_err)?;
        return Ok(Some(path_buf.to_string_lossy().to_string()));
    }
    Ok(None)
}

// =========================================================================
// Pipeline Control & Diagnostics
// =========================================================================

#[tauri::command]
pub async fn run_daily_pipeline(
    app: AppHandle,
    state: State<'_, AppState>,
    lookback_override: Option<u32>,
) -> Result<DailyBriefing, String> {
    let res = trigger_pipeline_execution(
        app,
        Arc::clone(&state.db),
        Arc::clone(&state.is_running),
        Arc::clone(&state.cancel_flag),
        "manual",
        lookback_override,
        true,
    )
    .await;
    if let Ok(mut guard) = state.last_manual_finished_at.lock() {
        *guard = Some(chrono::Local::now());
    }
    res.map_err(map_err)
}

#[tauri::command]
pub fn cancel_pipeline(state: State<'_, AppState>) -> Result<(), String> {
    state.cancel_flag.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub fn is_pipeline_running(state: State<'_, AppState>) -> bool {
    state.is_running.load(Ordering::SeqCst)
}

#[tauri::command]
pub fn get_pipeline_runs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<PipelineRun>, String> {
    state
        .db
        .list_pipeline_runs(limit.unwrap_or(15))
        .map_err(map_err)
}

// =========================================================================
// Desktop Utilities
// =========================================================================

#[tauri::command]
pub fn send_test_notification(app: AppHandle) -> Result<(), String> {
    app.notification()
        .builder()
        .title("AI Pulse · 推送测试成功")
        .body("Windows 原生每日 AI 研报通知已就绪，点击可随时打开桌面端查看。")
        .show()
        .map_err(map_err)
}

#[tauri::command]
pub fn open_external_url(app: AppHandle, url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err("仅允许打开 http/https 外部链接".to_string());
    }
    app.opener()
        .open_url(trimmed, None::<&str>)
        .map_err(map_err)
}

#[tauri::command]
pub fn open_data_directory(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let dir = state
        .db
        .db_path()
        .parent()
        .ok_or_else(|| "无法定位数据目录".to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(map_err)
}
