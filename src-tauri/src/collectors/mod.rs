pub mod community;
pub mod extractor;
pub mod github;
pub mod rss;
pub mod url_utils;

use crate::models::{RawItem, Source, SourceTestResult, SourceType};
use anyhow::Result;
use chrono::Utc;
use futures::stream::{self, StreamExt};
use reqwest::Client;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub struct SourceCollectionOutcome {
    pub source_id: String,
    pub source_name: String,
    pub fetched_at: String,
    pub items: Vec<RawItem>,
    pub error: Option<String>,
}

pub async fn collect_from_source(
    client: &Client,
    source: &Source,
    lookback_hours: u32,
) -> Result<Vec<RawItem>> {
    match source.source_type {
        SourceType::Rss | SourceType::GithubRelease => {
            rss::fetch_rss_source(client, source, lookback_hours).await
        }
        SourceType::GithubTrending => github::fetch_github_trending(client, source).await,
        SourceType::HfPapers => community::fetch_hf_daily_papers(client, source).await,
        SourceType::HfTrending => community::fetch_hf_trending_models(client, source).await,
        SourceType::Hn => community::fetch_hn_ai(client, source, lookback_hours).await,
        SourceType::Reddit => community::fetch_reddit_top(client, source, lookback_hours).await,
    }
}

pub async fn test_single_source(client: &Client, source: &Source) -> SourceTestResult {
    let start = Instant::now();
    // Use 168h (7 days) window for testing so low-frequency official blogs still return sample items
    match collect_from_source(client, source, 168).await {
        Ok(items) => {
            let samples = items.iter().take(5).map(|i| i.title.clone()).collect();
            SourceTestResult {
                ok: true,
                latency_ms: start.elapsed().as_millis() as u64,
                item_count: items.len(),
                sample_titles: samples,
                error: None,
            }
        }
        Err(e) => SourceTestResult {
            ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            item_count: 0,
            sample_titles: vec![],
            error: Some(e.to_string()),
        },
    }
}

pub async fn collect_all_enabled<F>(
    client: &Client,
    sources: Vec<Source>,
    lookback_hours: u32,
    on_progress: F,
) -> Vec<SourceCollectionOutcome>
where
    F: Fn(usize, usize, &str) + Send + Sync + 'static,
{
    let enabled: Vec<Source> = sources.into_iter().filter(|s| s.enabled).collect();
    let total = enabled.len();
    let completed = Arc::new(AtomicUsize::new(0));
    let on_progress = Arc::new(on_progress);

    stream::iter(enabled)
        .map(|source| {
            let client = client.clone();
            let completed = Arc::clone(&completed);
            let on_progress = Arc::clone(&on_progress);
            async move {
                let fetched_at = Utc::now().to_rfc3339();
                let res = collect_from_source(&client, &source, lookback_hours).await;
                let done = completed.fetch_add(1, Ordering::SeqCst) + 1;
                on_progress(done, total, &source.name);

                match res {
                    Ok(items) => SourceCollectionOutcome {
                        source_id: source.id,
                        source_name: source.name,
                        fetched_at,
                        items,
                        error: None,
                    },
                    Err(e) => SourceCollectionOutcome {
                        source_id: source.id,
                        source_name: source.name,
                        fetched_at,
                        items: Vec::new(),
                        error: Some(e.to_string()),
                    },
                }
            }
        })
        .buffer_unordered(10)
        .collect()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppSettings;
    use crate::network::client::build_http_client;
    use crate::storage::seed_sources::preset_sources;

    /// Run with: `cargo test --manifest-path src-tauri/Cargo.toml live_collect_all_free_sources -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_collect_all_free_sources() {
        let settings = AppSettings::default();
        let client = build_http_client(&settings, 20).expect("build client");
        let presets = preset_sources();
        let enabled_total = presets.iter().filter(|s| s.enabled).count();
        let outcomes = collect_all_enabled(&client, presets, 168, |_, _, _| {}).await;

        let mut ok_count = 0usize;
        let mut total_items = 0usize;
        for o in &outcomes {
            if o.error.is_none() {
                ok_count += 1;
                total_items += o.items.len();
                println!("[OK  ] {:36} -> {:3} items", o.source_name, o.items.len());
            } else {
                println!(
                    "[FAIL] {:36} -> {}",
                    o.source_name,
                    o.error.as_deref().unwrap_or("")
                );
            }
        }
        println!(
            "\nSUMMARY: {}/{} enabled free sources succeeded, {} total items collected (7d window)",
            ok_count, enabled_total, total_items
        );
        assert!(ok_count * 100 / enabled_total >= 85, "at least 85% of preset free sources should succeed");
        assert!(total_items >= 40, "expected >= 40 real AI items across 4 dimensions");
    }
}
