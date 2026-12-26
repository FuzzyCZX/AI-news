use crate::collectors::url_utils::{
    canonicalize_url, collapse_and_truncate, compute_content_hash, is_ai_related, strip_html_to_text,
};
use crate::models::{RawItem, Source, SourceType};
use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use reqwest::Client;
use serde_json::json;
use uuid::Uuid;

pub async fn fetch_rss_source(
    client: &Client,
    source: &Source,
    lookback_hours: u32,
) -> Result<Vec<RawItem>> {
    let resp = client
        .get(&source.url)
        .header("Accept", "application/atom+xml, application/rss+xml, application/xml, text/xml;q=0.9, */*;q=0.8")
        .send()
        .await
        .with_context(|| format!("请求信源失败: {}", source.url))?;

    let status = resp.status();
    if !status.is_success() {
        anyhow::bail!("HTTP {} from {}", status.as_u16(), source.url);
    }

    let bytes = resp.bytes().await.context("读取 RSS 响应体失败")?;
    let feed = feed_rs::parser::parse(&bytes[..])
        .with_context(|| format!("解析 RSS/Atom XML 失败: {}", source.url))?;

    let now = Utc::now();
    // Use generous window on fetch (lookback + 12h buffer); Stage 0 applies strict cutoff + cross-day dedup
    let cutoff = now - Duration::hours((lookback_hours as i64) + 12);
    let max_items = source
        .config_json
        .get("max_items")
        .and_then(|v| v.as_u64())
        .unwrap_or(20) as usize;

    let ai_filter_general = source
        .config_json
        .get("ai_only")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || source.url.contains("developer.chrome.com")
        || source.url.contains("blogs.windows.com")
        || source.url.contains("developer.nvidia.com");

    let repo_prefix = if source.source_type == SourceType::GithubRelease {
        extract_github_repo_slug(&source.url)
    } else {
        None
    };

    let mut items = Vec::new();
    for entry in feed.entries {
        if items.len() >= max_items {
            break;
        }

        let published_dt: DateTime<Utc> = entry
            .published
            .or(entry.updated)
            .unwrap_or(now);

        if published_dt < cutoff {
            continue;
        }

        let raw_title = entry
            .title
            .as_ref()
            .map(|t| collapse_and_truncate(&t.content, 240))
            .unwrap_or_default();
        if raw_title.is_empty() {
            continue;
        }

        let title = match &repo_prefix {
            Some(repo) if !raw_title.to_lowercase().contains(&repo.to_lowercase()) => {
                format!("[{}] {}", repo, raw_title)
            }
            _ => raw_title,
        };

        let link = entry
            .links
            .first()
            .map(|l| l.href.clone())
            .unwrap_or_else(|| entry.id.clone());
        if link.is_empty() || (!link.starts_with("http://") && !link.starts_with("https://")) {
            continue;
        }
        let canonical = canonicalize_url(&link);

        let raw_summary = entry
            .summary
            .as_ref()
            .map(|s| s.content.as_str())
            .or_else(|| entry.content.as_ref().and_then(|c| c.body.as_deref()))
            .unwrap_or("");
        let excerpt = strip_html_to_text(raw_summary, 900);

        if ai_filter_general && !is_ai_related(&format!("{} {}", title, excerpt)) {
            continue;
        }

        let author = entry.authors.first().map(|a| a.name.clone());
        let content_hash = compute_content_hash(&title, &canonical);

        items.push(RawItem {
            id: Uuid::new_v4().to_string(),
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            default_dimension: source.default_dimension,
            canonical_url: canonical,
            external_id: Some(entry.id),
            title,
            excerpt,
            author,
            published_at: published_dt.to_rfc3339(),
            fetched_at: now.to_rfc3339(),
            metrics: json!({}),
            content_hash,
        });
    }

    Ok(items)
}

fn extract_github_repo_slug(url_str: &str) -> Option<String> {
    let parsed = url::Url::parse(url_str).ok()?;
    if parsed.host_str()? != "github.com" {
        return None;
    }
    let segs: Vec<&str> = parsed.path_segments()?.collect();
    if segs.len() >= 2 {
        Some(format!("{}/{}", segs[0], segs[1]))
    } else {
        None
    }
}
