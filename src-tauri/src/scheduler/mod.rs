use crate::models::{DailyBriefing, LlmProvider, PipelineProgress};
use crate::pipeline::run_daily_briefing_pipeline;
use crate::storage::db::Database;
use crate::storage::secrets::load_llm_api_key;
use anyhow::Result;
use chrono::{DateTime, Duration, Local, NaiveTime};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

pub struct AppState {
    pub db: Arc<Database>,
    pub is_running: Arc<AtomicBool>,
    pub cancel_flag: Arc<AtomicBool>,
    pub last_manual_finished_at: Arc<Mutex<Option<DateTime<Local>>>>,
}

impl AppState {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            is_running: Arc::new(AtomicBool::new(false)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            last_manual_finished_at: Arc::new(Mutex::new(None)),
        }
    }
}

pub fn send_briefing_toast(app: &AppHandle, briefing: &DailyBriefing) {
    let mut parts = Vec::new();
    if briefing.stats.model_release > 0 {
        parts.push(format!("模型发布 {}", briefing.stats.model_release));
    }
    if briefing.stats.model_capability > 0 {
        parts.push(format!("前沿能力 {}", briefing.stats.model_capability));
    }
    if briefing.stats.open_source > 0 {
        parts.push(format!("开源方案 {}", briefing.stats.open_source));
    }
    if briefing.stats.tech_standard > 0 {
        parts.push(format!("技术标准 {}", briefing.stats.tech_standard));
    }
    let summary_line = if parts.is_empty() {
        format!("共精选 {} 条前沿 AI 动态", briefing.events.len())
    } else {
        parts.join(" · ")
    };

    let title = format!(
        "AI Pulse · 今日简报已送达（{} 条）",
        briefing.events.len()
    );
    let body = format!("{}\n{}", briefing.headline_theme, summary_line);

    let _ = app.notification().builder().title(title).body(body).show();
}

pub async fn trigger_pipeline_execution(
    app: AppHandle,
    db: Arc<Database>,
    is_running: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    trigger_type: &str,
    lookback_override: Option<u32>,
    notify_on_success: bool,
) -> Result<DailyBriefing> {
    if is_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        anyhow::bail!("已有研报生成任务正在运行中，请稍候");
    }

    cancel_flag.store(false, Ordering::SeqCst);

    let settings = db.get_settings()?;
    let api_key = load_llm_api_key().unwrap_or(None);

    let app_for_progress = app.clone();
    let res = run_daily_briefing_pipeline(
        Arc::clone(&db),
        settings.clone(),
        api_key,
        trigger_type,
        lookback_override,
        Arc::clone(&cancel_flag),
        move |progress: PipelineProgress| {
            let _ = app_for_progress.emit("pipeline://progress", &progress);
        },
    )
    .await;

    is_running.store(false, Ordering::SeqCst);

    match res {
        Ok(briefing) => {
            let _ = app.emit("briefing://updated", &briefing.briefing_date);
            if notify_on_success && settings.toast_enabled {
                send_briefing_toast(&app, &briefing);
            }
            Ok(briefing)
        }
        Err(e) => Err(e),
    }
}

pub fn spawn_background_scheduler(
    app: AppHandle,
    db: Arc<Database>,
    is_running: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    last_manual_finished_at: Arc<Mutex<Option<DateTime<Local>>>>,
) {
    tauri::async_runtime::spawn(async move {
        // Gentle startup delay so Windows network stack & proxy clients initialize after login
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;

        let mut last_attempt_date = String::new();
        let mut failed_attempts_today: u32 = 0;
        let mut next_retry_at: Option<DateTime<Local>> = None;

        loop {
            let now = Local::now();
            let today = now.format("%Y-%m-%d").to_string();

            if last_attempt_date != today {
                last_attempt_date = today.clone();
                failed_attempts_today = 0;
                next_retry_at = None;
            }

            let should_check = next_retry_at.map(|t| now >= t).unwrap_or(true);
            let recently_ran_manually = last_manual_finished_at
                .lock()
                .ok()
                .and_then(|g| *g)
                .map(|t| (now - t) < Duration::minutes(5))
                .unwrap_or(false);
            if should_check
                && !recently_ran_manually
                && failed_attempts_today < 3
                && !is_running.load(Ordering::SeqCst)
            {
                if let Ok(settings) = db.get_settings() {
                    let has_key = settings.llm_provider == LlmProvider::Ollama
                        || load_llm_api_key()
                            .ok()
                            .flatten()
                            .map(|k| !k.trim().is_empty())
                            .unwrap_or(false);

                    if settings.push_enabled && has_key {
                        let already_done = db.has_briefing_for_date(&today).unwrap_or(false);
                        if !already_done {
                            if let Some(target_time) = parse_hhmm(&settings.push_time) {
                                let now_time = now.time();
                                if now_time >= target_time {
                                    let diff_mins = (now_time - target_time).num_minutes();
                                    let trigger = if diff_mins <= 3 {
                                        Some("scheduled")
                                    } else if settings.catchup_on_boot {
                                        Some("catchup")
                                    } else {
                                        None
                                    };

                                    if let Some(trigger_type) = trigger {
                                        tracing::info!(
                                            "Scheduler triggering daily briefing ({}) for {}",
                                            trigger_type,
                                            today
                                        );
                                        let outcome = trigger_pipeline_execution(
                                            app.clone(),
                                            Arc::clone(&db),
                                            Arc::clone(&is_running),
                                            Arc::clone(&cancel_flag),
                                            trigger_type,
                                            None,
                                            true,
                                        )
                                        .await;

                                        match outcome {
                                            Ok(_) => {
                                                failed_attempts_today = 0;
                                                next_retry_at = None;
                                            }
                                            Err(e) => {
                                                tracing::warn!("Scheduled briefing failed: {:#}", e);
                                                failed_attempts_today += 1;
                                                let backoff_mins = match failed_attempts_today {
                                                    1 => 5,
                                                    2 => 15,
                                                    _ => 30,
                                                };
                                                next_retry_at =
                                                    Some(Local::now() + Duration::minutes(backoff_mins));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
}

fn parse_hhmm(raw: &str) -> Option<NaiveTime> {
    let trimmed = raw.trim();
    NaiveTime::parse_from_str(trimmed, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(trimmed, "%H:%M:%S"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hhmm() {
        assert_eq!(parse_hhmm("09:00"), NaiveTime::from_hms_opt(9, 0, 0));
        assert_eq!(parse_hhmm("21:35"), NaiveTime::from_hms_opt(21, 35, 0));
        assert_eq!(parse_hhmm("bad"), None);
    }
}
