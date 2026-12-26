use crate::collectors::rss::fetch_rss_source;
use crate::collectors::url_utils::{
    canonicalize_url, collapse_and_truncate, compute_content_hash, is_ai_related,
};
use crate::models::{RawItem, Source};
use anyhow::{Context, Result};
use chrono::{Duration, Utc};
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

// =========================================================================
// Hugging Face Daily Papers (Free Public API)
// =========================================================================

#[derive(Debug, Deserialize)]
struct HfDailyPaperEntry {
    #[serde(rename = "publishedAt")]
    published_at: Option<String>,
    title: Option<String>,
    summary: Option<String>,
    paper: Option<HfPaperInner>,
}

#[derive(Debug, Deserialize)]
struct HfPaperInner {
    id: String,
    title: Option<String>,
    summary: Option<String>,
    upvotes: Option<u64>,
    #[serde(rename = "githubRepo")]
    github_repo: Option<String>,
    #[serde(rename = "githubStars")]
    github_stars: Option<u64>,
    #[serde(rename = "ai_summary")]
    ai_summary: Option<String>,
}

pub async fn fetch_hf_daily_papers(client: &Client, source: &Source) -> Result<Vec<RawItem>> {
    let resp = client
        .get(&source.url)
        .send()
        .await
        .context("请求 Hugging Face Daily Papers API 失败")?;
    if !resp.status().is_success() {
        anyhow::bail!("HF Daily Papers HTTP {}", resp.status().as_u16());
    }
    let mut entries: Vec<HfDailyPaperEntry> = resp
        .json()
        .await
        .context("解析 HF Daily Papers JSON 失败")?;

    // Sort descending by upvotes so top papers appear first
    entries.sort_by(|a, b| {
        let ua = a.paper.as_ref().and_then(|p| p.upvotes).unwrap_or(0);
        let ub = b.paper.as_ref().and_then(|p| p.upvotes).unwrap_or(0);
        ub.cmp(&ua)
    });

    let limit = source
        .config_json
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(20) as usize;
    let now = Utc::now().to_rfc3339();
    let mut items = Vec::new();

    for entry in entries.into_iter().take(limit) {
        let Some(paper) = entry.paper else { continue };
        let title = paper
            .title
            .or(entry.title)
            .map(|t| collapse_and_truncate(&t, 220))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let url = canonicalize_url(&format!("https://huggingface.co/papers/{}", paper.id));
        let summary_text = paper
            .ai_summary
            .or(paper.summary)
            .or(entry.summary)
            .unwrap_or_default();
        let mut excerpt = collapse_and_truncate(&summary_text, 900);
        if let Some(ref gh) = paper.github_repo {
            excerpt.push_str(&format!(" | Code: {}", gh));
        }

        let upvotes = paper.upvotes.unwrap_or(0);
        let published_at = entry.published_at.unwrap_or_else(|| now.clone());
        let content_hash = compute_content_hash(&title, &url);

        items.push(RawItem {
            id: Uuid::new_v4().to_string(),
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            default_dimension: source.default_dimension,
            canonical_url: url,
            external_id: Some(paper.id),
            title,
            excerpt,
            author: None,
            published_at,
            fetched_at: now.clone(),
            metrics: json!({
                "upvotes": upvotes,
                "github_repo": paper.github_repo,
                "github_stars": paper.github_stars,
            }),
            content_hash,
        });
    }

    Ok(items)
}

// =========================================================================
// Hugging Face Trending Models (Free Public API)
// =========================================================================

#[derive(Debug, Deserialize)]
struct HfModelItem {
    id: String,
    #[serde(rename = "pipeline_tag")]
    pipeline_tag: Option<String>,
    likes: Option<u64>,
    downloads: Option<u64>,
    #[serde(rename = "trendingScore")]
    trending_score: Option<f64>,
    #[serde(rename = "lastModified")]
    last_modified: Option<String>,
    tags: Option<Vec<String>>,
}

pub async fn fetch_hf_trending_models(client: &Client, source: &Source) -> Result<Vec<RawItem>> {
    let resp = client
        .get(&source.url)
        .send()
        .await
        .context("请求 Hugging Face Trending Models API 失败")?;
    if !resp.status().is_success() {
        anyhow::bail!("HF Trending Models HTTP {}", resp.status().as_u16());
    }
    let models: Vec<HfModelItem> = resp
        .json()
        .await
        .context("解析 HF Trending Models JSON 失败")?;

    let limit = source
        .config_json
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(15) as usize;
    let is_spaces = source.url.contains("/api/spaces");
    let now = Utc::now().to_rfc3339();
    let mut items = Vec::new();

    for m in models.into_iter().take(limit) {
        let url = if is_spaces {
            canonicalize_url(&format!("https://huggingface.co/spaces/{}", m.id))
        } else {
            canonicalize_url(&format!("https://huggingface.co/{}", m.id))
        };
        let task = m
            .pipeline_tag
            .as_deref()
            .unwrap_or(if is_spaces { "space" } else { "model" });
        let likes = m.likes.unwrap_or(0);
        let downloads = m.downloads.unwrap_or(0);
        let score = m.trending_score.unwrap_or(0.0);
        let tags_str = m
            .tags
            .unwrap_or_default()
            .into_iter()
            .take(8)
            .collect::<Vec<_>>()
            .join(", ");

        let title = if is_spaces {
            format!("Hugging Face Trending Space: {}", m.id)
        } else {
            format!("Hugging Face Trending Model: {} ({})", m.id, task)
        };
        let excerpt = if is_spaces {
            format!(
                "热门开源 AI Space {} | Likes: {} | Trending Score: {:.1} | 标签: {}",
                m.id, likes, score, tags_str
            )
        } else {
            format!(
                "开源权重 {} | 任务类型: {} | Likes: {} | Downloads: {} | Trending Score: {:.1} | 标签: {}",
                m.id, task, likes, downloads, score, tags_str
            )
        };
        let content_hash = compute_content_hash(&title, &url);

        items.push(RawItem {
            id: Uuid::new_v4().to_string(),
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            default_dimension: source.default_dimension,
            canonical_url: url,
            external_id: Some(m.id),
            title,
            excerpt,
            author: None,
            published_at: m.last_modified.unwrap_or_else(|| now.clone()),
            fetched_at: now.clone(),
            metrics: json!({
                "likes": likes,
                "downloads": downloads,
                "trending_score": score,
                "pipeline_tag": task,
            }),
            content_hash,
        });
    }

    Ok(items)
}

// =========================================================================
// Hacker News Algolia API (Free Public API)
// =========================================================================

#[derive(Debug, Deserialize)]
struct HnSearchResponse {
    hits: Vec<HnHit>,
}

#[derive(Debug, Deserialize)]
struct HnHit {
    #[serde(rename = "objectID")]
    object_id: String,
    title: Option<String>,
    url: Option<String>,
    author: Option<String>,
    points: Option<u64>,
    num_comments: Option<u64>,
    created_at: Option<String>,
    story_text: Option<String>,
}

pub async fn fetch_hn_ai(
    client: &Client,
    source: &Source,
    lookback_hours: u32,
) -> Result<Vec<RawItem>> {
    let min_points = source
        .config_json
        .get("min_points")
        .and_then(|v| v.as_u64())
        .unwrap_or(80);
    let limit = source
        .config_json
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(25) as usize;

    let since_ts = (Utc::now() - Duration::hours((lookback_hours as i64) + 12)).timestamp();
    let api_url = format!(
        "{}?tags=story&numericFilters=created_at_i>{},points>={}&hitsPerPage=80",
        source.url.trim_end_matches('?'),
        since_ts,
        min_points
    );

    let resp = client
        .get(&api_url)
        .send()
        .await
        .context("请求 Hacker News Algolia API 失败")?;
    if !resp.status().is_success() {
        anyhow::bail!("HN Algolia HTTP {}", resp.status().as_u16());
    }

    let mut data: HnSearchResponse = resp.json().await.context("解析 HN JSON 失败")?;
    data.hits
        .sort_by(|a, b| b.points.unwrap_or(0).cmp(&a.points.unwrap_or(0)));

    let now = Utc::now().to_rfc3339();
    let mut items = Vec::new();

    for hit in data.hits {
        if items.len() >= limit {
            break;
        }
        let Some(title) = hit.title.filter(|t| !t.trim().is_empty()) else {
            continue;
        };
        let story_text = hit.story_text.unwrap_or_default();
        let target_url = hit
            .url
            .filter(|u| !u.trim().is_empty())
            .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={}", hit.object_id));

        if !is_ai_related(&format!("{} {} {}", title, target_url, story_text)) {
            continue;
        }

        let canonical = canonicalize_url(&target_url);
        let points = hit.points.unwrap_or(0);
        let comments = hit.num_comments.unwrap_or(0);
        let hn_discussion = format!("https://news.ycombinator.com/item?id={}", hit.object_id);
        let excerpt = if !story_text.trim().is_empty() {
            format!(
                "{} | HN 热度: {} points, {} comments ({})",
                collapse_and_truncate(&story_text, 600),
                points,
                comments,
                hn_discussion
            )
        } else {
            format!(
                "Hacker News 热议: {} points, {} comments | 讨论链接: {}",
                points, comments, hn_discussion
            )
        };

        let content_hash = compute_content_hash(&title, &canonical);
        items.push(RawItem {
            id: Uuid::new_v4().to_string(),
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            default_dimension: source.default_dimension,
            canonical_url: canonical,
            external_id: Some(hit.object_id),
            title: collapse_and_truncate(&title, 220),
            excerpt,
            author: hit.author,
            published_at: hit.created_at.unwrap_or_else(|| now.clone()),
            fetched_at: now.clone(),
            metrics: json!({
                "points": points,
                "comments": comments,
                "hn_discussion": hn_discussion,
            }),
            content_hash,
        });
    }

    Ok(items)
}

// =========================================================================
// Reddit Top JSON with Automatic RSS Fallback (Free Public Endpoints)
// =========================================================================

#[derive(Debug, Deserialize)]
struct RedditListing {
    data: RedditListingData,
}

#[derive(Debug, Deserialize)]
struct RedditListingData {
    children: Vec<RedditChild>,
}

#[derive(Debug, Deserialize)]
struct RedditChild {
    data: RedditPost,
}

#[derive(Debug, Deserialize)]
struct RedditPost {
    id: String,
    title: String,
    selftext: Option<String>,
    url: Option<String>,
    permalink: Option<String>,
    author: Option<String>,
    score: Option<i64>,
    num_comments: Option<u64>,
    created_utc: Option<f64>,
    stickied: Option<bool>,
}

pub async fn fetch_reddit_top(
    client: &Client,
    source: &Source,
    lookback_hours: u32,
) -> Result<Vec<RawItem>> {
    let resp = client
        .get(&source.url)
        .header(
            "User-Agent",
            "windows:com.aipulse.desktop:v0.1.0 (by /u/ai_pulse_reader)",
        )
        .send()
        .await;

    match resp {
        Ok(r) if r.status().is_success() => {
            let listing: RedditListing = r.json().await.context("解析 Reddit JSON 失败")?;
            let min_score = source
                .config_json
                .get("min_score")
                .and_then(|v| v.as_i64())
                .unwrap_or(50);
            let now = Utc::now().to_rfc3339();
            let mut items = Vec::new();

            for child in listing.data.children {
                let p = child.data;
                if p.stickied.unwrap_or(false) {
                    continue;
                }
                let score = p.score.unwrap_or(0);
                if score < min_score {
                    continue;
                }
                let permalink = p
                    .permalink
                    .map(|l| format!("https://www.reddit.com{}", l))
                    .unwrap_or_else(|| p.url.clone().unwrap_or_default());
                let target_url = p
                    .url
                    .filter(|u| !u.is_empty() && !u.contains("i.redd.it") && !u.contains("v.redd.it"))
                    .unwrap_or_else(|| permalink.clone());
                let canonical = canonicalize_url(&target_url);

                let body = p.selftext.unwrap_or_default();
                let comments = p.num_comments.unwrap_or(0);
                let excerpt = if !body.trim().is_empty() {
                    format!(
                        "{} | Reddit 热度: {}↑, {} comments",
                        collapse_and_truncate(&body, 750),
                        score,
                        comments
                    )
                } else {
                    format!("Reddit 社区热议: {}↑, {} comments | {}", score, comments, permalink)
                };

                let published_at = p
                    .created_utc
                    .and_then(|ts| chrono::DateTime::<Utc>::from_timestamp(ts as i64, 0))
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_else(|| now.clone());

                let content_hash = compute_content_hash(&p.title, &canonical);
                items.push(RawItem {
                    id: Uuid::new_v4().to_string(),
                    source_id: source.id.clone(),
                    source_name: source.name.clone(),
                    default_dimension: source.default_dimension,
                    canonical_url: canonical,
                    external_id: Some(p.id),
                    title: collapse_and_truncate(&p.title, 220),
                    excerpt,
                    author: p.author,
                    published_at,
                    fetched_at: now.clone(),
                    metrics: json!({
                        "score": score,
                        "comments": comments,
                        "permalink": permalink,
                    }),
                    content_hash,
                });
            }
            Ok(items)
        }
        _ => {
            // Automatic fallback to Reddit RSS feed when .json is rate-limited
            let mut rss_source = source.clone();
            if let Some(rss_url) = source.url.replace("/top.json", "/top/.rss").into() {
                rss_source.url = rss_url;
            }
            fetch_rss_source(client, &rss_source, lookback_hours).await
        }
    }
}
