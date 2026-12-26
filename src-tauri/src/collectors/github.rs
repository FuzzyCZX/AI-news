use crate::collectors::url_utils::{
    canonicalize_url, collapse_and_truncate, compute_content_hash, is_ai_related,
};
use crate::models::{RawItem, Source};
use anyhow::{Context, Result};
use chrono::Utc;
use reqwest::Client;
use scraper::{Html, Selector};
use serde_json::json;
use uuid::Uuid;

pub async fn fetch_github_trending(client: &Client, source: &Source) -> Result<Vec<RawItem>> {
    let resp = client
        .get(&source.url)
        .header("Accept", "text/html,application/xhtml+xml")
        .send()
        .await
        .with_context(|| format!("抓取 GitHub Trending 失败: {}", source.url))?;

    if !resp.status().is_success() {
        anyhow::bail!("GitHub Trending HTTP {}", resp.status().as_u16());
    }

    let html_body = resp.text().await.context("读取 GitHub Trending HTML 失败")?;
    let document = Html::parse_document(&html_body);

    let row_sel = Selector::parse("article.Box-row").unwrap();
    let link_sel = Selector::parse("h2 a").unwrap();
    let desc_sel = Selector::parse("p").unwrap();
    let lang_sel = Selector::parse("span[itemprop='programmingLanguage']").unwrap();
    let stars_today_sel = Selector::parse("span.d-inline-block.float-sm-right").unwrap();
    let total_stars_sel = Selector::parse("a[href$='/stargazers']").unwrap();

    let ai_only = source
        .config_json
        .get("ai_only")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let limit = source
        .config_json
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(25) as usize;

    let now = Utc::now().to_rfc3339();
    let mut items = Vec::new();

    for row in document.select(&row_sel) {
        if items.len() >= limit {
            break;
        }
        let Some(a_el) = row.select(&link_sel).next() else {
            continue;
        };
        let Some(href) = a_el.value().attr("href") else {
            continue;
        };
        let repo_slug = href.trim_start_matches('/').trim().to_string();
        if repo_slug.is_empty() {
            continue;
        }
        let full_url = canonicalize_url(&format!("https://github.com/{}", repo_slug));

        let description = row
            .select(&desc_sel)
            .next()
            .map(|el| collapse_and_truncate(&el.text().collect::<Vec<_>>().join(" "), 500))
            .unwrap_or_default();

        let language = row
            .select(&lang_sel)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let stars_today = row
            .select(&stars_today_sel)
            .next()
            .map(|el| collapse_and_truncate(&el.text().collect::<Vec<_>>().join(" "), 64))
            .unwrap_or_default();

        let total_stars = row
            .select(&total_stars_sel)
            .next()
            .map(|el| collapse_and_truncate(&el.text().collect::<Vec<_>>().join(" "), 32))
            .unwrap_or_default();

        let combined = format!("{} {} {}", repo_slug, description, language);
        if ai_only && !is_ai_related(&combined) {
            continue;
        }

        let title = if stars_today.is_empty() {
            format!("GitHub Trending: {}", repo_slug)
        } else {
            format!("GitHub Trending: {} ({})", repo_slug, stars_today)
        };

        let excerpt = format!(
            "{} | 语言: {} | 总 Stars: {} | 今日新增: {}",
            if description.is_empty() {
                "无项目简介"
            } else {
                &description
            },
            if language.is_empty() { "N/A" } else { &language },
            if total_stars.is_empty() { "N/A" } else { &total_stars },
            if stars_today.is_empty() { "N/A" } else { &stars_today },
        );

        let content_hash = compute_content_hash(&title, &full_url);
        items.push(RawItem {
            id: Uuid::new_v4().to_string(),
            source_id: source.id.clone(),
            source_name: source.name.clone(),
            default_dimension: source.default_dimension,
            canonical_url: full_url,
            external_id: Some(repo_slug),
            title,
            excerpt,
            author: None,
            published_at: now.clone(),
            fetched_at: now.clone(),
            metrics: json!({
                "total_stars": total_stars,
                "stars_today": stars_today,
                "language": language,
            }),
            content_hash,
        });
    }

    Ok(items)
}
