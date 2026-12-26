use crate::collectors::url_utils::collapse_and_truncate;
use crate::models::RawItem;
use futures::stream::{self, StreamExt};
use reqwest::Client;
use scraper::{Html, Selector};
use std::time::Duration;

/// Fetches concise metadata + first paragraphs for items with very short excerpts (e.g., HN link-only posts).
pub async fn enrich_short_excerpts(client: &Client, items: &mut [RawItem], max_enrich: usize) {
    let indices: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            let needs_more = item.excerpt.chars().count() < 120
                || item.excerpt.starts_with("Hacker News 热议:");
            let safe_web = (item.canonical_url.starts_with("https://")
                || item.canonical_url.starts_with("http://"))
                && !item.canonical_url.ends_with(".pdf")
                && !item.canonical_url.contains("youtube.com")
                && !item.canonical_url.contains("twitter.com")
                && !item.canonical_url.contains("x.com");
            needs_more && safe_web
        })
        .take(max_enrich)
        .map(|(idx, _)| idx)
        .collect();

    if indices.is_empty() {
        return;
    }

    let targets: Vec<(usize, String)> = indices
        .into_iter()
        .map(|i| (i, items[i].canonical_url.clone()))
        .collect();

    let results: Vec<(usize, Option<String>)> = stream::iter(targets)
        .map(|(idx, url)| {
            let client = client.clone();
            async move {
                let extra = fetch_single_excerpt(&client, &url).await;
                (idx, extra)
            }
        })
        .buffer_unordered(6)
        .collect()
        .await;

    for (idx, extra) in results {
        if let Some(snippet) = extra {
            if !snippet.is_empty() {
                if items[idx].excerpt.is_empty() {
                    items[idx].excerpt = snippet;
                } else {
                    items[idx].excerpt = format!("{} | 页面摘要: {}", items[idx].excerpt, snippet);
                }
            }
        }
    }
}

async fn fetch_single_excerpt(client: &Client, url: &str) -> Option<String> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(6))
        .header("Accept", "text/html,application/xhtml+xml")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !content_type.contains("text/html") && !content_type.is_empty() {
        return None;
    }

    let body = resp.text().await.ok()?;
    // Guard against huge HTML pages
    let trimmed_html: String = body.chars().take(120_000).collect();
    let doc = Html::parse_document(&trimmed_html);

    let mut parts: Vec<String> = Vec::new();
    for meta_css in [
        "meta[property='og:description']",
        "meta[name='description']",
        "meta[name='twitter:description']",
    ] {
        if let Ok(sel) = Selector::parse(meta_css) {
            if let Some(el) = doc.select(&sel).next() {
                if let Some(c) = el.value().attr("content") {
                    let clean = collapse_and_truncate(c, 360);
                    if clean.chars().count() >= 25 {
                        parts.push(clean);
                        break;
                    }
                }
            }
        }
    }

    if let Ok(p_sel) = Selector::parse("article p, main p, p") {
        let mut p_text = String::new();
        for el in doc.select(&p_sel) {
            let txt = collapse_and_truncate(&el.text().collect::<Vec<_>>().join(" "), 300);
            if txt.chars().count() >= 45 {
                if !p_text.is_empty() {
                    p_text.push(' ');
                }
                p_text.push_str(&txt);
                if p_text.chars().count() >= 650 {
                    break;
                }
            }
        }
        if !p_text.is_empty() {
            parts.push(collapse_and_truncate(&p_text, 700));
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(collapse_and_truncate(&parts.join(" — "), 850))
    }
}
