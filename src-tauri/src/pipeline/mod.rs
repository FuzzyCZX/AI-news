pub mod dedup;
pub mod llm_client;
pub mod prompts;

use crate::collectors::{collect_all_enabled, extractor::enrich_short_excerpts};
use crate::models::{
    AppSettings, DailyBriefing, Dimension, DimensionStats, EventSourceLink, LlmProvider, NewsEvent,
    PipelineProgress, RawItem, Tier, TokenUsage, TopHighlight,
};
use crate::network::client::{build_http_client, build_llm_client};
use crate::pipeline::dedup::filter_and_dedup_candidates;
use crate::pipeline::llm_client::call_llm_json;
use crate::pipeline::prompts::{build_stage1_prompts, build_stage2_prompts, SelectedClusterInput};
use crate::storage::db::Database;
use anyhow::{Context, Result};
use chrono::Local;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct Stage1Response {
    #[serde(default)]
    clusters: Vec<Stage1Cluster>,
}

#[derive(Debug, Deserialize)]
struct Stage1Cluster {
    #[serde(default)]
    cluster_id: String,
    #[serde(default, deserialize_with = "de_usize_vec_loose")]
    item_ids: Vec<usize>,
    #[serde(default)]
    dimension: String,
    #[serde(default)]
    tier: String,
    #[serde(default = "default_score", deserialize_with = "de_i32_loose")]
    score: i32,
}

fn default_score() -> i32 {
    65
}

fn de_i32_loose<'de, D>(deserializer: D) -> std::result::Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(i as i32)
            } else if let Some(f) = n.as_f64() {
                Ok(f.round() as i32)
            } else {
                Ok(65)
            }
        }
        serde_json::Value::String(s) => Ok(s.trim().parse::<f64>().map(|f| f.round() as i32).unwrap_or(65)),
        _ => Ok(65),
    }
}

fn de_usize_vec_loose<'de, D>(deserializer: D) -> std::result::Result<Vec<usize>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    let mut out = Vec::new();
    if let serde_json::Value::Array(arr) = val {
        for item in arr {
            match item {
                serde_json::Value::Number(n) => {
                    if let Some(u) = n.as_u64() {
                        out.push(u as usize);
                    }
                }
                serde_json::Value::String(s) => {
                    if let Ok(u) = s.trim().parse::<usize>() {
                        out.push(u);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Deserialize)]
struct Stage2Response {
    #[serde(default)]
    headline_theme: String,
    #[serde(default)]
    executive_summary: String,
    #[serde(default)]
    top_highlights: Vec<Stage2Highlight>,
    #[serde(default)]
    events: Vec<Stage2Event>,
}

#[derive(Debug, Deserialize)]
struct Stage2Highlight {
    cluster_id: String,
    reason: String,
}

#[derive(Debug, Deserialize)]
struct Stage2Event {
    cluster_id: String,
    #[serde(default)]
    dimension: String,
    #[serde(default)]
    tier: String,
    #[serde(default = "default_score", deserialize_with = "de_i32_loose")]
    score: i32,
    #[serde(default)]
    zh_title: String,
    en_title: Option<String>,
    #[serde(default)]
    summary_what: String,
    #[serde(default)]
    summary_why: String,
    #[serde(default)]
    summary_impact: String,
    #[serde(default)]
    key_metrics: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
}

pub async fn run_daily_briefing_pipeline<F>(
    db: Arc<Database>,
    settings: AppSettings,
    api_key: Option<String>,
    trigger_type: &str,
    lookback_override: Option<u32>,
    cancel_flag: Arc<AtomicBool>,
    emit_progress: F,
) -> Result<DailyBriefing>
where
    F: Fn(PipelineProgress) + Send + Sync + 'static,
{
    if settings.llm_provider != LlmProvider::Ollama
        && api_key.as_deref().map(|k| k.trim().is_empty()).unwrap_or(true)
    {
        anyhow::bail!("尚未配置 LLM API Key，请先在「设置 → LLM 模型配置」中填写（默认推荐 DeepSeek）");
    }

    let run_id = Uuid::new_v4().to_string();
    let started_at = Local::now().to_rfc3339();
    let briefing_date = Local::now().format("%Y-%m-%d").to_string();
    let lookback_hours = lookback_override.unwrap_or(settings.lookback_hours);

    db.create_pipeline_run(&run_id, trigger_type, &started_at)?;

    let emit = Arc::new(emit_progress);
    let result = execute_pipeline_inner(
        &db,
        &settings,
        api_key.as_deref(),
        &run_id,
        &briefing_date,
        lookback_hours,
        Arc::clone(&cancel_flag),
        Arc::clone(&emit),
    )
    .await;

    let finished_at = Local::now().to_rfc3339();
    match result {
        Ok((briefing, fetched_count, candidate_count)) => {
            let _ = db.finish_pipeline_run(
                &run_id,
                &finished_at,
                "succeeded",
                fetched_count,
                candidate_count,
                briefing.events.len(),
                &briefing.token_usage,
                None,
            );
            emit(PipelineProgress {
                run_id,
                stage: "done".to_string(),
                message: format!("今日研报已生成，共精选 {} 条前沿情报", briefing.events.len()),
                current: briefing.events.len(),
                total: briefing.events.len(),
                percent: 100,
            });
            Ok(briefing)
        }
        Err(e) => {
            let full_err = format!("{:#}", e);
            tracing::error!("Pipeline run {} failed: {}", run_id, full_err);
            let status = if cancel_flag.load(Ordering::SeqCst) {
                "cancelled"
            } else {
                "failed"
            };
            let _ = db.finish_pipeline_run(
                &run_id,
                &finished_at,
                status,
                0,
                0,
                0,
                &TokenUsage::default(),
                Some(&full_err),
            );
            emit(PipelineProgress {
                run_id,
                stage: "error".to_string(),
                message: full_err,
                current: 0,
                total: 0,
                percent: 0,
            });
            Err(e)
        }
    }
}

async fn execute_pipeline_inner<F>(
    db: &Arc<Database>,
    settings: &AppSettings,
    api_key: Option<&str>,
    run_id: &str,
    briefing_date: &str,
    lookback_hours: u32,
    cancel_flag: Arc<AtomicBool>,
    emit: Arc<F>,
) -> Result<(DailyBriefing, usize, usize)>
where
    F: Fn(PipelineProgress) + Send + Sync + 'static,
{
    let check_cancel = || -> Result<()> {
        if cancel_flag.load(Ordering::SeqCst) {
            anyhow::bail!("任务已被用户取消");
        }
        Ok(())
    };

    let feed_client = build_http_client(settings, 18)?;
    let llm_client = build_llm_client(settings, 120)?;

    // =========================================================================
    // Step 1: Concurrent Collection from Enabled Free Sources
    // =========================================================================
    let sources = db.list_sources()?;
    let enabled_count = sources.iter().filter(|s| s.enabled).count();
    if enabled_count == 0 {
        anyhow::bail!("当前没有启用任何信源，请先在「信源中心」中至少开启一个信源");
    }

    emit(PipelineProgress {
        run_id: run_id.to_string(),
        stage: "collecting".to_string(),
        message: format!("正在并发采集 {} 个一手免费信源...", enabled_count),
        current: 0,
        total: enabled_count,
        percent: 5,
    });

    let emit_c = Arc::clone(&emit);
    let run_id_c = run_id.to_string();
    let outcomes = collect_all_enabled(&feed_client, sources, lookback_hours, move |done, total, name| {
        let pct = 5 + ((done * 35) / total.max(1)) as u8;
        emit_c(PipelineProgress {
            run_id: run_id_c.clone(),
            stage: "collecting".to_string(),
            message: format!("已采集 ({}/{}) · {}", done, total, name),
            current: done,
            total,
            percent: pct.min(40),
        });
    })
    .await;

    check_cancel()?;

    let mut all_raw: Vec<RawItem> = Vec::new();
    let mut ok_sources = 0usize;
    for outcome in outcomes {
        let status = if outcome.error.is_none() {
            ok_sources += 1;
            "ok"
        } else {
            "error"
        };
        let _ = db.update_source_health(
            &outcome.source_id,
            &outcome.fetched_at,
            status,
            outcome.error.as_deref(),
            outcome.items.len(),
        );
        all_raw.extend(outcome.items);
    }

    let fetched_count = all_raw.len();
    if fetched_count == 0 {
        anyhow::bail!(
            "未能从已启用的信源拉取到任何内容（成功源 {}/{}）。请检查网络或代理设置后重试。",
            ok_sources,
            enabled_count
        );
    }

    let _ = db.upsert_raw_items(&all_raw);

    // =========================================================================
    // Step 2 (Stage 0): Time-Window, Cross-Day Dedup & Excerpt Enrichment
    // =========================================================================
    emit(PipelineProgress {
        run_id: run_id.to_string(),
        stage: "dedup".to_string(),
        message: format!("已拉取 {} 条原始资讯，正在跨日去重与正文补全...", fetched_count),
        current: 0,
        total: fetched_count,
        percent: 45,
    });

    let prev_urls = db.get_previously_published_urls(briefing_date)?;
    let mut candidates = filter_and_dedup_candidates(all_raw, &prev_urls, lookback_hours, 14, 140);

    if candidates.is_empty() {
        anyhow::bail!(
            "近 {} 小时内未发现未推送过的新增 AI 资讯（原始拉取 {} 条均已归档）。你可以尝试在设置中调大回溯时间窗。",
            lookback_hours,
            fetched_count
        );
    }

    enrich_short_excerpts(&feed_client, &mut candidates, 24).await;
    check_cancel()?;

    let candidate_count = candidates.len();

    // =========================================================================
    // Step 3 (Stage 1): LLM Triage, Relevance Filtering & Cross-Source Clustering
    // =========================================================================
    let mut total_usage = TokenUsage::default();
    let max_daily = settings.max_daily_items.clamp(6, 30);
    let triage_model = settings.llm_triage_model.as_deref();

    emit(PipelineProgress {
        run_id: run_id.to_string(),
        stage: "triage".to_string(),
        message: format!(
            "Stage 1 · 正在调用 {} 对 {} 条候选进行降噪、跨源聚类与打分...",
            triage_model.unwrap_or(&settings.llm_model),
            candidate_count
        ),
        current: 0,
        total: candidate_count,
        percent: 55,
    });

    let indexed: Vec<(usize, &RawItem)> = candidates.iter().enumerate().collect();
    let batch_size = 55usize;
    let batches: Vec<&[(usize, &RawItem)]> = indexed.chunks(batch_size).collect();
    let mut merged_clusters: Vec<Stage1Cluster> = Vec::new();

    for (batch_idx, chunk) in batches.iter().enumerate() {
        check_cancel()?;
        let per_batch_target = if batches.len() == 1 {
            max_daily
        } else {
            (max_daily + 6).min(24)
        };
        let (sys_p, usr_p) = build_stage1_prompts(chunk, per_batch_target);
        let (json_val, usage) = call_llm_json(
            &llm_client,
            settings,
            api_key,
            triage_model,
            &sys_p,
            &usr_p,
            8192,
        )
        .await
        .with_context(|| format!("Stage 1 聚类打分（批次 {}/{}）失败", batch_idx + 1, batches.len()))?;
        total_usage.add(&usage);

        let parsed: Stage1Response = serde_json::from_value(json_val)
            .context("Stage 1 返回 JSON 缺少 clusters 字段")?;
        for mut c in parsed.clusters {
            // Ensure unique cluster_id across batches
            c.cluster_id = format!("b{}_{}", batch_idx + 1, c.cluster_id);
            merged_clusters.push(c);
        }
    }

    // Sanitize cluster item_ids, deduplicate overlapping indices, and select top N with dimension balance
    let mut used_item_indices: HashSet<usize> = HashSet::new();
    merged_clusters.sort_by(|a, b| b.score.cmp(&a.score));

    let mut clean_clusters: Vec<SelectedClusterInput<'_>> = Vec::new();
    for (seq, c) in merged_clusters.into_iter().enumerate() {
        let mut items_for_cluster: Vec<&RawItem> = Vec::new();
        for idx in c.item_ids {
            if idx < candidates.len() && used_item_indices.insert(idx) {
                items_for_cluster.push(&candidates[idx]);
            }
        }
        if items_for_cluster.is_empty() {
            continue;
        }
        clean_clusters.push(SelectedClusterInput {
            cluster_id: format!("c{}", seq + 1),
            dimension: Dimension::from_str_loose(&c.dimension),
            tier: Tier::from_str_loose(&c.tier).as_str().to_string(),
            score: c.score.clamp(1, 100),
            items: items_for_cluster,
        });
    }

    if clean_clusters.is_empty() {
        anyhow::bail!("LLM 在 Stage 1 过滤后未选出任何高价值 AI 事件，可稍后重试或扩大回溯窗口。");
    }

    // Balance selection across the 4 dimensions while preserving top scores
    let selected_clusters = select_balanced_top_n(clean_clusters, max_daily);
    check_cancel()?;

    // =========================================================================
    // Step 4 (Stage 2): LLM Deep Chinese Briefing & Executive Overview
    // =========================================================================
    emit(PipelineProgress {
        run_id: run_id.to_string(),
        stage: "synthesize".to_string(),
        message: format!(
            "Stage 2 · 正在调用 {} 撰写 {} 条中文结构化研报与今日总览...",
            settings.llm_model,
            selected_clusters.len()
        ),
        current: 0,
        total: selected_clusters.len(),
        percent: 76,
    });

    let (sys_p2, usr_p2) = build_stage2_prompts(briefing_date, &selected_clusters);
    let (stage2_val, usage2) = call_llm_json(
        &llm_client,
        settings,
        api_key,
        None,
        &sys_p2,
        &usr_p2,
        8192,
    )
    .await
    .context("Stage 2 生成中文研报失败")?;
    total_usage.add(&usage2);

    let stage2: Stage2Response =
        serde_json::from_value(stage2_val).context("Stage 2 返回 JSON 结构不符合预期")?;

    check_cancel()?;

    // =========================================================================
    // Step 5: Assemble Verified DailyBriefing & Persist to SQLite
    // =========================================================================
    emit(PipelineProgress {
        run_id: run_id.to_string(),
        stage: "saving".to_string(),
        message: "正在校验信源链接并归档至本地数据库...".to_string(),
        current: 1,
        total: 1,
        percent: 94,
    });

    let cluster_map: HashMap<&str, &SelectedClusterInput<'_>> = selected_clusters
        .iter()
        .map(|c| (c.cluster_id.as_str(), c))
        .collect();

    let briefing_id = Uuid::new_v4().to_string();
    let generated_at = Local::now().to_rfc3339();

    let mut cluster_to_event_id: HashMap<String, (String, String, Dimension, Tier)> =
        HashMap::new();
    let mut events: Vec<NewsEvent> = Vec::new();
    let mut stats = DimensionStats::default();

    for ev in stage2.events {
        let Some(orig_cluster) = cluster_map.get(ev.cluster_id.as_str()) else {
            continue;
        };
        if ev.zh_title.trim().is_empty() {
            continue;
        }

        let event_id = Uuid::new_v4().to_string();
        let dim = if ev.dimension.trim().is_empty() {
            orig_cluster.dimension
        } else {
            Dimension::from_str_loose(&ev.dimension)
        };
        let tier = if ev.tier.trim().is_empty() {
            Tier::from_str_loose(&orig_cluster.tier)
        } else {
            Tier::from_str_loose(&ev.tier)
        };
        let score = if ev.score > 0 {
            ev.score.clamp(1, 100)
        } else {
            orig_cluster.score
        };

        // Strictly bind sources from original RawItems so URLs are 100% genuine and never hallucinated
        let sources: Vec<EventSourceLink> = orig_cluster
            .items
            .iter()
            .map(|it| EventSourceLink {
                source_name: it.source_name.clone(),
                url: it.canonical_url.clone(),
                original_title: it.title.clone(),
                published_at: Some(it.published_at.clone()),
            })
            .collect();

        match dim {
            Dimension::ModelRelease => stats.model_release += 1,
            Dimension::ModelCapability => stats.model_capability += 1,
            Dimension::OpenSource => stats.open_source += 1,
            Dimension::TechStandard => stats.tech_standard += 1,
        }
        stats.total += 1;

        cluster_to_event_id.insert(
            ev.cluster_id.clone(),
            (event_id.clone(), ev.zh_title.trim().to_string(), dim, tier),
        );

        events.push(NewsEvent {
            id: event_id,
            briefing_id: briefing_id.clone(),
            briefing_date: briefing_date.to_string(),
            dimension: dim,
            tier,
            score,
            zh_title: ev.zh_title.trim().to_string(),
            en_title: ev.en_title.filter(|s| !s.trim().is_empty()),
            summary_what: ev.summary_what.trim().to_string(),
            summary_why: ev.summary_why.trim().to_string(),
            summary_impact: ev.summary_impact.trim().to_string(),
            key_metrics: ev
                .key_metrics
                .into_iter()
                .map(|m| m.trim().to_string())
                .filter(|m| !m.is_empty())
                .take(4)
                .collect(),
            tags: ev
                .tags
                .into_iter()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .take(5)
                .collect(),
            is_read: false,
            is_starred: false,
            created_at: generated_at.clone(),
            sources,
        });
    }

    if events.is_empty() {
        anyhow::bail!("Stage 2 生成的事件列表为空，请检查模型配置后重试");
    }

    events.sort_by(|a, b| b.score.cmp(&a.score));

    let mut top_highlights: Vec<TopHighlight> = stage2
        .top_highlights
        .into_iter()
        .filter_map(|h| {
            let (ev_id, zh_title, dim, tier) = cluster_to_event_id.get(&h.cluster_id)?;
            Some(TopHighlight {
                event_id: ev_id.clone(),
                zh_title: zh_title.clone(),
                reason: h.reason.trim().to_string(),
                dimension: *dim,
                tier: *tier,
            })
        })
        .take(5)
        .collect();

    if top_highlights.is_empty() {
        for ev in events.iter().take(3) {
            top_highlights.push(TopHighlight {
                event_id: ev.id.clone(),
                zh_title: ev.zh_title.clone(),
                reason: ev.summary_what.clone(),
                dimension: ev.dimension,
                tier: ev.tier,
            });
        }
    }

    let headline_theme = if stage2.headline_theme.trim().is_empty() {
        events
            .first()
            .map(|e| e.zh_title.clone())
            .unwrap_or_else(|| format!("{} AI 前沿日报", briefing_date))
    } else {
        stage2.headline_theme.trim().to_string()
    };

    let executive_summary = if stage2.executive_summary.trim().is_empty() {
        format!(
            "今日共精选 {} 条前沿 AI 动态，涵盖模型发布、最新能力、开源方案与各端技术标准更新。",
            events.len()
        )
    } else {
        stage2.executive_summary.trim().to_string()
    };

    let briefing = DailyBriefing {
        id: briefing_id,
        briefing_date: briefing_date.to_string(),
        headline_theme,
        executive_summary,
        top_highlights,
        stats,
        model_used: settings.llm_model.clone(),
        token_usage: total_usage,
        generated_at,
        events,
    };

    db.save_daily_briefing(&briefing)?;
    let _ = db.clear_old_raw_items(14);

    // Reload so preserved is_read / is_starred flags are reflected immediately
    let saved = db
        .get_briefing_by_date(briefing_date)?
        .unwrap_or(briefing);

    Ok((saved, fetched_count, candidate_count))
}

fn select_balanced_top_n<'a>(
    mut clusters: Vec<SelectedClusterInput<'a>>,
    max_n: usize,
) -> Vec<SelectedClusterInput<'a>> {
    if clusters.len() <= max_n {
        return clusters;
    }

    clusters.sort_by(|a, b| b.score.cmp(&a.score));

    // Guarantee up to 2 highest-scoring items from each dimension that has real entries,
    // then fill remaining slots strictly by score.
    let mut picked_indices: HashSet<usize> = HashSet::new();
    let mut dim_counts: HashMap<Dimension, usize> = HashMap::new();

    for (idx, c) in clusters.iter().enumerate() {
        let count = dim_counts.entry(c.dimension).or_insert(0);
        if *count < 2 && picked_indices.len() < max_n {
            *count += 1;
            picked_indices.insert(idx);
        }
    }

    for idx in 0..clusters.len() {
        if picked_indices.len() >= max_n {
            break;
        }
        picked_indices.insert(idx);
    }

    let mut result: Vec<SelectedClusterInput<'a>> = clusters
        .into_iter()
        .enumerate()
        .filter(|(idx, _)| picked_indices.contains(idx))
        .map(|(_, c)| c)
        .collect();
    result.sort_by(|a, b| b.score.cmp(&a.score));
    result
}

pub fn format_briefing_markdown(briefing: &DailyBriefing) -> String {
    let mut md = String::new();
    md.push_str(&format!(
        "# AI Pulse 每日研报 · {}\n\n",
        briefing.briefing_date
    ));
    md.push_str(&format!("> **今日主线**：{}\n\n", briefing.headline_theme));
    md.push_str(&format!("{}\n\n", briefing.executive_summary));

    if !briefing.top_highlights.is_empty() {
        md.push_str("## 今日必看 Top 速览\n\n");
        for (i, h) in briefing.top_highlights.iter().enumerate() {
            md.push_str(&format!(
                "{}. **[{}级] {}** — {}\n",
                i + 1,
                h.tier.as_str(),
                h.zh_title,
                h.reason
            ));
        }
        md.push('\n');
    }

    let dims = [
        Dimension::ModelRelease,
        Dimension::ModelCapability,
        Dimension::OpenSource,
        Dimension::TechStandard,
    ];

    for dim in dims {
        let dim_events: Vec<&NewsEvent> = briefing
            .events
            .iter()
            .filter(|e| e.dimension == dim)
            .collect();
        if dim_events.is_empty() {
            continue;
        }
        md.push_str(&format!("## {}（{} 条）\n\n", dim.zh_label(), dim_events.len()));
        for ev in dim_events {
            md.push_str(&format!("### [{}] {}\n", ev.tier.as_str(), ev.zh_title));
            if let Some(ref en) = ev.en_title {
                md.push_str(&format!("*{}*\n\n", en));
            }
            if !ev.key_metrics.is_empty() {
                md.push_str(&format!(
                    "- **关键指标**：{}\n",
                    ev.key_metrics.join(" · ")
                ));
            }
            md.push_str(&format!("- **核心事实**：{}\n", ev.summary_what));
            md.push_str(&format!("- **技术突破**：{}\n", ev.summary_why));
            md.push_str(&format!("- **参考价值**：{}\n", ev.summary_impact));
            if !ev.sources.is_empty() {
                let links: Vec<String> = ev
                    .sources
                    .iter()
                    .map(|s| format!("[{}]({})", s.source_name, s.url))
                    .collect();
                md.push_str(&format!("- **信源链接**：{}\n", links.join(" | ")));
            }
            md.push('\n');
        }
    }

    md.push_str(&format!(
        "---\n*由 AI Pulse 自动生成 · 模型: {} · Tokens: {} · 时间: {}*\n",
        briefing.model_used, briefing.token_usage.total_tokens, briefing.generated_at
    ));
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stage1_loose_deserialization() {
        let json = serde_json::json!({
            "clusters": [
                {
                    "cluster_id": "c1",
                    "item_ids": ["0", 5, "12"],
                    "dimension": "model_release",
                    "tier": "S",
                    "score": 93.6
                },
                {
                    "cluster_id": "c2",
                    "item_ids": [2],
                    "dimension": "open_source",
                    "tier": "A",
                    "score": "81"
                }
            ]
        });
        let parsed: Stage1Response = serde_json::from_value(json).expect("loose parse");
        assert_eq!(parsed.clusters.len(), 2);
        assert_eq!(parsed.clusters[0].item_ids, vec![0, 5, 12]);
        assert_eq!(parsed.clusters[0].score, 94);
        assert_eq!(parsed.clusters[1].score, 81);
    }
}
