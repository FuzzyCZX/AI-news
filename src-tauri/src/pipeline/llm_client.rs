use crate::models::{AppSettings, LlmProvider, LlmTestResult, TokenUsage};
use crate::network::client::build_llm_client;
use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Instant;

pub struct LlmCompletion {
    pub content: String,
    pub finish_reason: Option<String>,
    pub has_reasoning_content: bool,
    pub usage: TokenUsage,
}

pub async fn call_llm_json(
    client: &Client,
    settings: &AppSettings,
    api_key: Option<&str>,
    model_override: Option<&str>,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
) -> Result<(Value, TokenUsage)> {
    let model = model_override
        .filter(|m| !m.trim().is_empty())
        .unwrap_or(&settings.llm_model);

    let mut last_err: Option<anyhow::Error> = None;
    let mut total_usage = TokenUsage::default();

    for attempt in 0..3 {
        let prompt_for_attempt = if attempt == 0 {
            user_prompt.to_string()
        } else {
            format!(
                "{}\n\n【重要提醒】你上一次返回的内容未能被解析为合法 JSON。请严格只输出一个完整合法的 JSON 对象，不要包含任何 Markdown 代码块或额外解释文字。",
                user_prompt
            )
        };

        let call_res = match settings.llm_provider {
            LlmProvider::Anthropic => {
                call_anthropic(
                    client,
                    &settings.llm_base_url,
                    api_key,
                    model,
                    system_prompt,
                    &prompt_for_attempt,
                    settings.llm_temperature,
                    max_tokens,
                )
                .await
            }
            _ => {
                let disable_deepseek_thinking = settings.llm_provider == LlmProvider::Deepseek
                    && !model.to_lowercase().contains("reasoner")
                    && !model.to_lowercase().contains("pro");
                call_openai_compatible(
                    client,
                    &settings.llm_base_url,
                    api_key,
                    model,
                    system_prompt,
                    &prompt_for_attempt,
                    settings.llm_temperature,
                    max_tokens,
                    true,
                    disable_deepseek_thinking,
                )
                .await
            }
        };

        match call_res {
            Ok(completion) => {
                total_usage.add(&completion.usage);
                match extract_json_value(&completion.content) {
                    Ok(parsed) => return Ok((parsed, total_usage)),
                    Err(e) => {
                        let extra = if completion.finish_reason.as_deref() == Some("length") {
                            format!(
                                "{}（输出触发 max_tokens={} 上限被截断，finish_reason=length）",
                                e, max_tokens
                            )
                        } else {
                            e.to_string()
                        };
                        tracing::warn!(
                            "LLM JSON parse failed (attempt {}/3, model={}): {}",
                            attempt + 1,
                            model,
                            extra
                        );
                        last_err = Some(anyhow::anyhow!(extra));
                    }
                }
            }
            Err(e) => {
                let msg = format!("{:#}", e);
                tracing::warn!(
                    "LLM call failed (attempt {}/3, model={}): {}",
                    attempt + 1,
                    model,
                    msg
                );
                last_err = Some(e);
                // Do not retry deterministic 4xx client/auth/model errors
                if msg.contains("HTTP 400")
                    || msg.contains("HTTP 401")
                    || msg.contains("HTTP 402")
                    || msg.contains("HTTP 403")
                    || msg.contains("HTTP 404")
                {
                    break;
                }
                if attempt < 2 {
                    tokio::time::sleep(std::time::Duration::from_secs((attempt as u64 + 1) * 2))
                        .await;
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("LLM 调用失败")))
}

#[allow(clippy::too_many_arguments)]
async fn call_openai_compatible(
    client: &Client,
    base_url: &str,
    api_key: Option<&str>,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    temperature: f32,
    max_tokens: u32,
    request_json_mode: bool,
    disable_thinking: bool,
) -> Result<LlmCompletion> {
    let endpoint = format!("{}/chat/completions", base_url.trim().trim_end_matches('/'));
    let model_lower = model.to_lowercase();

    let is_reasoner = model_lower.contains("reasoner")
        || model_lower.starts_with("o1")
        || model_lower.starts_with("o3")
        || model_lower.starts_with("o4");

    let mut body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ],
        "max_tokens": max_tokens,
    });

    if !is_reasoner {
        body["temperature"] = json!(temperature);
        if request_json_mode {
            body["response_format"] = json!({ "type": "json_object" });
        }
    }

    // DeepSeek V4/V4.1 enables thinking mode by default; disable it for structured JSON extraction unless rejected
    if disable_thinking {
        body["thinking"] = json!({ "type": "disabled" });
    }

    tracing::info!(
        "Calling OpenAI-compatible LLM: endpoint={}, model={}, max_tokens={}, json_mode={}, disable_thinking={}",
        endpoint,
        model,
        max_tokens,
        request_json_mode && !is_reasoner,
        disable_thinking
    );

    let mut req = client.post(&endpoint).json(&body);
    if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
        req = req.bearer_auth(key.trim());
    }

    let resp = req
        .send()
        .await
        .with_context(|| format!("请求 LLM 接口失败: {}", endpoint))?;
    let status = resp.status();
    let resp_text = resp.text().await.context("读取 LLM 响应失败")?;

    // Auto-fallback if gateway rejects `thinking` parameter
    if status.as_u16() == 400 && disable_thinking && resp_text.to_lowercase().contains("thinking") {
        tracing::warn!("Gateway rejected `thinking` field, retrying without it");
        return Box::pin(call_openai_compatible(
            client,
            base_url,
            api_key,
            model,
            system_prompt,
            user_prompt,
            temperature,
            max_tokens,
            request_json_mode,
            false,
        ))
        .await;
    }

    // Auto-fallback if a custom OpenAI-compatible gateway rejects `response_format`
    if status.as_u16() == 400
        && request_json_mode
        && resp_text.to_lowercase().contains("response_format")
    {
        tracing::warn!("Gateway rejected `response_format`, retrying without it");
        return Box::pin(call_openai_compatible(
            client,
            base_url,
            api_key,
            model,
            system_prompt,
            user_prompt,
            temperature,
            max_tokens,
            false,
            disable_thinking,
        ))
        .await;
    }

    if !status.is_success() {
        let preview: String = resp_text.chars().take(400).collect();
        let mut hint = String::new();
        if base_url.contains("api.deepseek.com")
            && (preview.to_lowercase().contains("model not exist")
                || preview.to_lowercase().contains("invalid model"))
        {
            hint = "（提示：DeepSeek 官方 API 模型名应填写 deepseek-flash 或 deepseek-v4-pro，而非页面版本号）"
                .to_string();
        }
        anyhow::bail!("LLM HTTP {}: {}{}", status.as_u16(), preview, hint);
    }

    let parsed: Value = serde_json::from_str(&resp_text).context("解析 LLM API JSON 响应失败")?;
    let content = parsed
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let finish_reason = parsed
        .pointer("/choices/0/finish_reason")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let has_reasoning_content = parsed
        .pointer("/choices/0/message/reasoning_content")
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    if content.trim().is_empty() {
        if has_reasoning_content && finish_reason.as_deref() == Some("length") {
            anyhow::bail!(
                "LLM 思考过程消耗了全部 max_tokens({}) 导致正文为空（finish_reason=length），建议切换为 deepseek-flash",
                max_tokens
            );
        }
        anyhow::bail!(
            "LLM 返回内容为空（finish_reason={:?}, has_reasoning={}）",
            finish_reason,
            has_reasoning_content
        );
    }

    let usage = TokenUsage {
        prompt_tokens: parsed
            .pointer("/usage/prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        completion_tokens: parsed
            .pointer("/usage/completion_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        total_tokens: parsed
            .pointer("/usage/total_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
    };

    Ok(LlmCompletion {
        content,
        finish_reason,
        has_reasoning_content,
        usage,
    })
}

#[allow(clippy::too_many_arguments)]
async fn call_anthropic(
    client: &Client,
    base_url: &str,
    api_key: Option<&str>,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    temperature: f32,
    max_tokens: u32,
) -> Result<LlmCompletion> {
    let key = api_key
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| anyhow::anyhow!("未配置 Anthropic API Key"))?;
    let base = base_url.trim().trim_end_matches('/');
    let endpoint = if base.ends_with("/v1") {
        format!("{}/messages", base)
    } else {
        format!("{}/v1/messages", base)
    };

    let body = json!({
        "model": model,
        "max_tokens": max_tokens,
        "temperature": temperature,
        "system": system_prompt,
        "messages": [
            { "role": "user", "content": user_prompt }
        ]
    });

    let resp = client
        .post(&endpoint)
        .header("x-api-key", key.trim())
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .with_context(|| format!("请求 Anthropic 接口失败: {}", endpoint))?;

    let status = resp.status();
    let resp_text = resp.text().await.context("读取 Anthropic 响应失败")?;
    if !status.is_success() {
        let preview: String = resp_text.chars().take(400).collect();
        anyhow::bail!("Anthropic HTTP {}: {}", status.as_u16(), preview);
    }

    let parsed: Value = serde_json::from_str(&resp_text).context("解析 Anthropic JSON 失败")?;
    let mut content = String::new();
    if let Some(arr) = parsed.get("content").and_then(|v| v.as_array()) {
        for block in arr {
            if block.get("type").and_then(|v| v.as_str()) == Some("text") {
                if let Some(t) = block.get("text").and_then(|v| v.as_str()) {
                    content.push_str(t);
                }
            }
        }
    }

    let input_tokens = parsed
        .pointer("/usage/input_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let output_tokens = parsed
        .pointer("/usage/output_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let stop_reason = parsed
        .get("stop_reason")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    Ok(LlmCompletion {
        content,
        finish_reason: stop_reason,
        has_reasoning_content: false,
        usage: TokenUsage {
            prompt_tokens: input_tokens,
            completion_tokens: output_tokens,
            total_tokens: input_tokens + output_tokens,
        },
    })
}

/// Robustly extracts JSON even when wrapped in `<think>...</think>` or markdown code fences.
pub fn extract_json_value(raw: &str) -> Result<Value> {
    let mut cleaned = raw.trim().to_string();

    while let Some(start) = cleaned.find("<think>") {
        if let Some(end) = cleaned.find("</think>") {
            if end > start {
                cleaned.replace_range(start..end + "</think>".len(), "");
                continue;
            }
        }
        break;
    }

    let trimmed = cleaned.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return Ok(v);
    }

    let without_fence = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```JSON"))
        .or_else(|| trimmed.strip_prefix("```"))
        .map(|s| s.trim())
        .and_then(|s| s.strip_suffix("```"))
        .map(|s| s.trim())
        .unwrap_or(trimmed);

    if let Ok(v) = serde_json::from_str::<Value>(without_fence) {
        return Ok(v);
    }

    if let (Some(start), Some(end)) = (without_fence.find('{'), without_fence.rfind('}')) {
        if end > start {
            let slice = &without_fence[start..=end];
            if let Ok(v) = serde_json::from_str::<Value>(slice) {
                return Ok(v);
            }
        }
    }

    let preview: String = trimmed.chars().take(240).collect();
    anyhow::bail!("无法从模型输出提取合法 JSON，预览: {}", preview)
}

pub async fn test_llm_connection(settings: &AppSettings, api_key: Option<&str>) -> LlmTestResult {
    let start = Instant::now();
    let client = match build_llm_client(settings, 25) {
        Ok(c) => c,
        Err(e) => {
            return LlmTestResult {
                ok: false,
                latency_ms: start.elapsed().as_millis() as u64,
                model: settings.llm_model.clone(),
                reply_preview: String::new(),
                error: Some(format!("{:#}", e)),
            };
        }
    };

    if settings.llm_provider != LlmProvider::Ollama
        && api_key.map(|k| k.trim().is_empty()).unwrap_or(true)
    {
        return LlmTestResult {
            ok: false,
            latency_ms: 0,
            model: settings.llm_model.clone(),
            reply_preview: String::new(),
            error: Some("请先输入 API Key".to_string()),
        };
    }

    let sys = "你是连接测试助手，请严格返回合法 JSON 对象。";
    let usr = "请返回 JSON：{\"status\":\"ok\",\"message\":\"AI Pulse 连接成功\"}";

    match call_llm_json(&client, settings, api_key, None, sys, usr, 256).await {
        Ok((val, _)) => LlmTestResult {
            ok: true,
            latency_ms: start.elapsed().as_millis() as u64,
            model: settings.llm_model.clone(),
            reply_preview: val
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("连接正常")
                .to_string(),
            error: None,
        },
        Err(e) => LlmTestResult {
            ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            model: settings.llm_model.clone(),
            reply_preview: String::new(),
            error: Some(format!("{:#}", e)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_json_handles_think_and_fences() {
        let raw = "<think>let me organize</think>\n```json\n{\"clusters\":[{\"id\":1}]}\n```";
        let v = extract_json_value(raw).expect("should extract");
        assert_eq!(v["clusters"][0]["id"], 1);
    }
}
