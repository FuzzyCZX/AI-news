use crate::models::{Dimension, RawItem};
use chrono::{DateTime, Duration, Utc};
use std::collections::{HashMap, HashSet};

fn normalize_title_key(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn engagement_score(item: &RawItem) -> f64 {
    let m = &item.metrics;
    let mut score = 0.0;
    if let Some(pts) = m.get("points").and_then(|v| v.as_f64()) {
        score += pts.min(1000.0) * 0.4;
    }
    if let Some(up) = m.get("upvotes").and_then(|v| v.as_f64()) {
        score += up.min(500.0) * 0.8;
    }
    if let Some(sc) = m.get("score").and_then(|v| v.as_f64()) {
        score += sc.min(1000.0) * 0.3;
    }
    if let Some(ts) = m.get("trending_score").and_then(|v| v.as_f64()) {
        score += ts.min(200.0) * 1.2;
    }
    if let Some(likes) = m.get("likes").and_then(|v| v.as_f64()) {
        score += (likes + 1.0).ln() * 15.0;
    }
    if let Some(stars_today) = m.get("stars_today").and_then(|v| v.as_str()) {
        let digits: String = stars_today.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<f64>() {
            score += n.min(2000.0) * 0.5;
        }
    }
    // Give slight priority bonus to official model release & tech standard feeds so they are never crowded out
    match item.default_dimension {
        Dimension::ModelRelease => score += 45.0,
        Dimension::TechStandard => score += 40.0,
        Dimension::ModelCapability => score += 25.0,
        Dimension::OpenSource => score += 15.0,
    }
    score
}

/// Stage 0: Zero-token time-window filtering, cross-day URL dedup, intra-batch dedup, and fair candidate capping.
pub fn filter_and_dedup_candidates(
    raw_items: Vec<RawItem>,
    previously_published_urls: &HashSet<String>,
    lookback_hours: u32,
    max_per_source: usize,
    max_total: usize,
) -> Vec<RawItem> {
    let now = Utc::now();
    let strict_cutoff = now - Duration::hours(lookback_hours as i64);
    let relaxed_cutoff = now - Duration::hours((lookback_hours as i64) + 24);

    let filter_with_cutoff = |cutoff: DateTime<Utc>| -> Vec<RawItem> {
        let mut seen_urls: HashSet<String> = HashSet::new();
        let mut seen_titles: HashSet<String> = HashSet::new();
        let mut filtered: Vec<RawItem> = Vec::new();

        for item in &raw_items {
            if previously_published_urls.contains(&item.canonical_url) {
                continue;
            }
            if let Ok(dt) = DateTime::parse_from_rfc3339(&item.published_at) {
                if dt.with_timezone(&Utc) < cutoff {
                    continue;
                }
            }
            if !seen_urls.insert(item.canonical_url.clone()) {
                continue;
            }
            let title_key = normalize_title_key(&item.title);
            if title_key.chars().count() >= 12 && !seen_titles.insert(title_key) {
                continue;
            }
            filtered.push(item.clone());
        }
        filtered
    };

    let mut candidates = filter_with_cutoff(strict_cutoff);
    // On quiet days (e.g. weekends), gently widen cutoff so users still get a meaningful briefing
    if candidates.len() < 12 {
        candidates = filter_with_cutoff(relaxed_cutoff);
    }

    // Sort by engagement + dimension priority + recency
    candidates.sort_by(|a, b| {
        let sa = engagement_score(a);
        let sb = engagement_score(b);
        sb.partial_cmp(&sa)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.published_at.cmp(&a.published_at))
    });

    // Apply per-source cap to keep balanced diversity across sources
    let mut per_source_count: HashMap<String, usize> = HashMap::new();
    let mut capped = Vec::with_capacity(candidates.len().min(max_total));
    for item in candidates {
        let entry = per_source_count.entry(item.source_id.clone()).or_insert(0);
        if *entry >= max_per_source {
            continue;
        }
        *entry += 1;
        capped.push(item);
        if capped.len() >= max_total {
            break;
        }
    }

    capped
}
