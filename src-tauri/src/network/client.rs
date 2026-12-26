use crate::models::{AppSettings, ConnectivityProbeResult, ConnectivityReport, ProxyMode};
use anyhow::{Context, Result};
use reqwest::{Client, NoProxy, Proxy};
use std::time::{Duration, Instant};

const USER_AGENT: &str = "AI-Pulse-Desktop/0.1 (+https://github.com/ai-pulse-desktop)";

/// Detects the active Windows system proxy (compatible with Clash / v2rayN / Windows Internet Settings).
#[cfg(windows)]
pub fn detect_system_proxy() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings")
    {
        let enabled: u32 = hkcu.get_value("ProxyEnable").unwrap_or(0);
        if enabled == 1 {
            if let Ok(server) = hkcu.get_value::<String, _>("ProxyServer") {
                if let Some(parsed) = normalize_windows_proxy_string(&server) {
                    return Some(parsed);
                }
            }
        }
    }

    // Fallback to standard environment variables if system proxy isn't enabled
    for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return normalize_proxy_url(trimmed);
            }
        }
    }

    None
}

#[cfg(not(windows))]
pub fn detect_system_proxy() -> Option<String> {
    for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return normalize_proxy_url(trimmed);
            }
        }
    }
    None
}

/// Parses both simple ("127.0.0.1:7890") and per-protocol ("http=127.0.0.1:7890;https=127.0.0.1:7890;socks=127.0.0.1:7891") strings.
pub fn normalize_windows_proxy_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.contains('=') {
        let mut https_val = None;
        let mut http_val = None;
        let mut socks_val = None;
        for part in trimmed.split(';') {
            let part = part.trim();
            if let Some((scheme, addr)) = part.split_once('=') {
                let addr = addr.trim();
                if addr.is_empty() {
                    continue;
                }
                match scheme.trim().to_lowercase().as_str() {
                    "https" => https_val = Some(addr.to_string()),
                    "http" => http_val = Some(addr.to_string()),
                    "socks" | "socks5" => socks_val = Some(addr.to_string()),
                    _ => {}
                }
            }
        }
        if let Some(v) = https_val.or(http_val) {
            return normalize_proxy_url(&v);
        }
        if let Some(v) = socks_val {
            return if v.contains("://") {
                Some(v)
            } else {
                Some(format!("socks5h://{}", v))
            };
        }
        None
    } else {
        normalize_proxy_url(trimmed)
    }
}

pub fn normalize_proxy_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("socks5://")
        || trimmed.starts_with("socks5h://")
    {
        Some(trimmed.to_string())
    } else {
        Some(format!("http://{}", trimmed))
    }
}

pub fn resolve_effective_proxy(mode: ProxyMode, manual_url: &str) -> Option<String> {
    match mode {
        ProxyMode::Direct => None,
        ProxyMode::Manual => normalize_proxy_url(manual_url),
        ProxyMode::System => detect_system_proxy(),
    }
}

pub fn is_localhost_url(url_str: &str) -> bool {
    if let Ok(parsed) = url::Url::parse(url_str) {
        if let Some(host) = parsed.host_str() {
            let h = host.to_lowercase();
            return h == "localhost" || h == "127.0.0.1" || h == "::1" || h == "[::1]";
        }
    }
    false
}

pub fn build_http_client(settings: &AppSettings, timeout_secs: u64) -> Result<Client> {
    let effective_proxy = resolve_effective_proxy(settings.proxy_mode, &settings.proxy_url);
    build_client_with_proxy(effective_proxy.as_deref(), timeout_secs)
}

pub fn build_llm_client(settings: &AppSettings, timeout_secs: u64) -> Result<Client> {
    if settings.llm_bypass_proxy || is_localhost_url(&settings.llm_base_url) {
        build_client_with_proxy(None, timeout_secs)
    } else {
        build_http_client(settings, timeout_secs)
    }
}

fn build_client_with_proxy(proxy_url: Option<&str>, timeout_secs: u64) -> Result<Client> {
    let mut builder = Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(timeout_secs))
        .pool_max_idle_per_host(8);

    match proxy_url {
        Some(url) => {
            let mut proxy = Proxy::all(url)
                .with_context(|| format!("无效的代理地址: {}", url))?;
            if let Some(np) = NoProxy::from_string("localhost,127.0.0.1,::1") {
                proxy = proxy.no_proxy(Some(np));
            }
            builder = builder.proxy(proxy);
        }
        None => {
            builder = builder.no_proxy();
        }
    }

    builder.build().context("Failed to construct HTTP client")
}

async fn probe_url(client: &Client, target: &str, label: &str) -> ConnectivityProbeResult {
    let start = Instant::now();
    match client.get(target).send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let ok = status < 500;
            ConnectivityProbeResult {
                target: target.to_string(),
                label: label.to_string(),
                ok,
                latency_ms: start.elapsed().as_millis() as u64,
                status_code: Some(status),
                detail: format!("HTTP {}", status),
            }
        }
        Err(e) => ConnectivityProbeResult {
            target: target.to_string(),
            label: label.to_string(),
            ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            status_code: None,
            detail: e.to_string(),
        },
    }
}

pub async fn run_connectivity_check(settings: &AppSettings) -> Result<ConnectivityReport> {
    let effective_proxy = resolve_effective_proxy(settings.proxy_mode, &settings.proxy_url);
    let feed_client = build_http_client(settings, 12)?;
    let llm_client = build_llm_client(settings, 12)?;

    let llm_probe_url = settings.llm_base_url.trim().trim_end_matches('/').to_string();

    let (p1, p2, p3, p4, p5) = tokio::join!(
        probe_url(&feed_client, "https://github.com/trending", "GitHub"),
        probe_url(
            &feed_client,
            "https://huggingface.co/api/daily_papers?limit=1",
            "Hugging Face"
        ),
        probe_url(&feed_client, "https://openai.com/news/rss.xml", "OpenAI RSS"),
        probe_url(
            &feed_client,
            "https://hn.algolia.com/api/v1/search?query=AI&hitsPerPage=1",
            "Hacker News API"
        ),
        probe_url(&llm_client, &llm_probe_url, "LLM 端点连通性"),
    );

    Ok(ConnectivityReport {
        effective_proxy,
        llm_bypass_proxy: settings.llm_bypass_proxy,
        probes: vec![p1, p2, p3, p4, p5],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_windows_proxy_parsing() {
        assert_eq!(
            normalize_windows_proxy_string("127.0.0.1:7890"),
            Some("http://127.0.0.1:7890".to_string())
        );
        assert_eq!(
            normalize_windows_proxy_string("http=127.0.0.1:7890;https=127.0.0.1:7890;socks=127.0.0.1:7891"),
            Some("http://127.0.0.1:7890".to_string())
        );
        assert_eq!(
            normalize_windows_proxy_string("socks=127.0.0.1:10808"),
            Some("socks5h://127.0.0.1:10808".to_string())
        );
        assert!(is_localhost_url("http://127.0.0.1:11434/v1"));
        assert!(!is_localhost_url("https://api.deepseek.com/v1"));
    }
}
