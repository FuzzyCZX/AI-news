use regex::Regex;
use scraper::Html;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;
use url::Url;

const TRACKING_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "ref",
    "ref_src",
    "fbclid",
    "gclid",
    "mc_cid",
    "mc_eid",
    "si",
];

pub fn canonicalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let Ok(mut parsed) = Url::parse(trimmed) else {
        return trimmed.to_string();
    };
    parsed.set_fragment(None);
    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let lower = k.to_lowercase();
            !TRACKING_PARAMS.contains(&lower.as_str())
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if pairs.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in pairs {
            ser.append_pair(&k, &v);
        }
        parsed.set_query(Some(&ser.finish()));
    }
    let trimmed_path = parsed.path().trim_end_matches('/').to_string();
    if !trimmed_path.is_empty() && trimmed_path != parsed.path() {
        parsed.set_path(&trimmed_path);
    }
    let mut s = parsed.to_string();
    if s.ends_with('/') && parsed.path() != "/" {
        s.pop();
    }
    s
}

pub fn strip_html_to_text(html: &str, max_chars: usize) -> String {
    let fragment = Html::parse_fragment(html);
    let mut text = String::new();
    for node in fragment.root_element().text() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(node);
    }
    collapse_and_truncate(&text, max_chars)
}

pub fn collapse_and_truncate(input: &str, max_chars: usize) -> String {
    let collapsed: String = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = collapsed.chars().count();
    if count <= max_chars {
        collapsed
    } else {
        let mut cut: String = collapsed.chars().take(max_chars.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

pub fn compute_content_hash(title: &str, canonical_url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(title.trim().to_lowercase().as_bytes());
    hasher.update(b"|");
    hasher.update(canonical_url.as_bytes());
    hex::encode(hasher.finalize())
}

/// High-precision AI / LLM / Frontier Tech keyword filter used for general feeds (HN, GitHub Trending).
pub fn is_ai_related(text: &str) -> bool {
    static AI_REGEX: OnceLock<Regex> = OnceLock::new();
    let re = AI_REGEX.get_or_init(|| {
        Regex::new(concat!(
            r"(?i)(",
            r"\b(ai|agi|llm|llms|vlm|vla|ml|nlp|rag|moe|rlhf|grpo|dpo|lora|qlora|gguf|fp8|fp4|nvfp4|int4|awq|gptq|kv\s*cache)\b",
            r"|\b(openai|anthropic|claude|deepmind|gemini|deepseek|qwen|llama|mistral|grok|xai|kimi|moonshot|glm|zhipu|minimax|doubao|seed|cohere|perplexity)\b",
            r"|\b(gpt-?\d|o[134]-?(mini|pro|preview)?|sonnet|opus|haiku|veo|sora|flux|whisper|dall-?e|midjourney)\b",
            r"|\b(vllm|sglang|ollama|llama\.cpp|llamacpp|transformers|huggingface|hugging\s*face|diffusers|safetensors|onnx|directml|mlx|litert|webgpu|webnn|tensorrt|triton|cuda|flashattention)\b",
            r"|\b(mcp|model\s*context\s*protocol|a2a|agent2agent|computer\s*use|function\s*calling|tool\s*use|langgraph|langchain|crewai|autogen|dify|browser-?use|codex|cursor|windsurf|copilot)\b",
            r"|\b(swe-?bench|lmarena|chatbot\s*arena|livebench|artificial\s*analysis|benchmark|leaderboard|sota|eval|evals)\b",
            r"|\b(neural\s*net|transformer|diffusion|multimodal|reasoning\s*model|embedding|vector\s*db|fine-?tun|pre-?train|post-?train|distill|quantiz|inference|tokeniz|context\s*window|agentic|ai\s*agent|coding\s*agent|voice\s*agent|speech-to-text|text-to-video|text-to-image|world\s*model|embodied|robotics|arxiv)\b",
            r"|大模型|人工智能|智能体|多模态|推理模型|开源权重|基准测试|微调|量化",
            r")"
        ))
        .expect("valid AI regex")
    });
    re.is_match(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonicalize_url() {
        assert_eq!(
            canonicalize_url("https://openai.com/blog/test/?utm_source=hn&id=42#top"),
            "https://openai.com/blog/test?id=42"
        );
        assert_eq!(
            canonicalize_url("https://github.com/vllm-project/vllm/releases/tag/v0.8.0"),
            "https://github.com/vllm-project/vllm/releases/tag/v0.8.0"
        );
    }

    #[test]
    fn test_ai_keyword_filter() {
        assert!(is_ai_related("DeepSeek releases new open-weight reasoning model"));
        assert!(is_ai_related("Model Context Protocol (MCP) updates streamable HTTP transport"));
        assert!(is_ai_related("vLLM adds FP8 KV cache acceleration"));
        assert!(!is_ai_related("Show HN: Fast SQLite email client in Go"));
        assert!(!is_ai_related("CSS Grid layout tips for HTML tables"));
    }

    #[test]
    fn test_cjk_safe_truncation() {
        let s = "这是一个用于测试中文截断安全性的超长字符串内容";
        let cut = collapse_and_truncate(s, 10);
        assert_eq!(cut.chars().count(), 10);
        assert!(cut.ends_with('…'));
    }
}
