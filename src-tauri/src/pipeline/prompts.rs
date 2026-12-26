use crate::collectors::url_utils::collapse_and_truncate;
use crate::models::{Dimension, RawItem};
use serde_json::json;

pub fn build_stage1_prompts(
    candidates: &[(usize, &RawItem)],
    target_clusters: usize,
) -> (String, String) {
    let system = r#"你是「AI Pulse」的高级 AI 技术情报主编，负责从全球一手候选资讯中完成：降噪过滤、同事件跨源合并、四大维度精准归类与重要度打分。

【四大维度定义】
1. "model_release"（前沿模型发布 / 测评分刷新）：新模型或新版本发布、价格与上下文窗口更新、主流评测基准（LMArena、SWE-bench、LiveBench、GPQA、AIME 等）SOTA 刷新或权威实测对比。
2. "model_capability"（前沿模型最新能力）：推理范式创新、原生多模态（图/音/视频）、Agent / Computer Use、关键 API 新能力，以及高影响力的前沿论文/技术报告。
3. "open_source"（热门社区开源方案）：GitHub / Hugging Face 飙升开源项目、新开源权重、核心推理/微调/Agent 框架（vLLM、llama.cpp、SGLang、Ollama、Transformers、LangGraph 等）重大版本更新、HN / LocalLLaMA 硬核开源热议。
4. "tech_standard"（各端技术标准更新）：Agent 与工具互操作协议（MCP、A2A、OpenAI/Anthropic API 规范）、Web 端标准（W3C WebNN、WebGPU、Chrome Built-in AI、Transformers.js）、PC/移动端 AI 运行时（ONNX Runtime、DirectML / Windows AI、Apple MLX、LiteRT）、模型格式与安全标准（GGUF、Safetensors 等）。

【筛选与聚类原则】
- 严格剔除：与 AI 技术无关的内容、纯营销软文、基础入门教程、无实质内容的小修小补（如普通依赖小版本 bump）。
- 跨源同事件合并：如果多个候选条目讨论的是同一个发布、同一个开源项目或同一项标准更新（例如官方博客 + HN 讨论 + GitHub Release），必须把它们的 idx 合并到同一个 cluster 的 item_ids 中！
- 评级标准：
  - "S"（重磅，score 85–100）：旗舰模型发布、主流 SOTA 刷新、现象级开源突破、重大跨端协议/标准更新。
  - "A"（重要，score 68–84）：重要能力升级、主流开源框架重要 Release、高热度硬核论文或实用开源方案。
  - "B"（关注，score 50–67）：有参考价值的细分工具、社区值得关注的新趋势。
- 尽量在有真实高质量更新的维度上保持均衡，不要全挤在一个维度；最多输出指定数量以内的精选事件簇。

你必须严格只返回一个合法 JSON 对象，结构如下：
{
  "clusters": [
    {
      "cluster_id": "c1",
      "item_ids": [0, 5],
      "dimension": "model_release",
      "tier": "S",
      "score": 94,
      "topic_hint": "一句话说明该事件核心主题"
    }
  ]
}"#
    .to_string();

    let compact_items: Vec<serde_json::Value> = candidates
        .iter()
        .map(|(idx, item)| {
            json!({
                "idx": idx,
                "source": item.source_name,
                "hint_dim": item.default_dimension.as_str(),
                "title": item.title,
                "snippet": collapse_and_truncate(&item.excerpt, 240),
                "published_at": item.published_at,
                "metrics": item.metrics,
            })
        })
        .collect();

    let user = format!(
        "请从以下 {} 条候选中筛选、聚类并打分，最多输出 {} 个高价值事件簇（按 score 从高到低排序）。\n\n候选列表 JSON：\n{}",
        compact_items.len(),
        target_clusters,
        serde_json::to_string(&compact_items).unwrap_or_default()
    );

    (system, user)
}

pub struct SelectedClusterInput<'a> {
    pub cluster_id: String,
    pub dimension: Dimension,
    pub tier: String,
    pub score: i32,
    pub items: Vec<&'a RawItem>,
}

pub fn build_stage2_prompts(
    briefing_date: &str,
    clusters: &[SelectedClusterInput<'_>],
) -> (String, String) {
    let system = r#"你是「AI Pulse」的首席中文 AI 技术研报主编。你的任务是将已经完成跨源聚类的当日核心 AI 事件，撰写为高密度、客观精准、面向工程师与技术决策者的中文每日研报。

【严格写作准则】
1. 绝不编造数据：所有跑分数字、参数量、协议版本号、Star 数、支持特性必须严格来源于输入素材；素材未提及的具体指标不要自行杜撰。
2. 拒绝标题党：zh_title 精准凝练（16–36 字），直接点出主体与核心动作/突破；en_title 保留最重要的原始英文标题（若原文为中文可留 null）。
3. 三段式结构化精炼（中文自然流畅，直奔干货，不要空话套话）：
   - summary_what（核心事实，40–90 字）：清晰交代发布主体、版本/项目名及具体做了什么。
   - summary_why（技术突破与亮点，40–100 字）：聚焦关键数据指标、架构创新、能力边界变化或协议机制升级。
   - summary_impact（实践参考与影响，30–75 字）：点出对开发者选型、端侧/云端落地、开源生态或行业标准的实际价值。
4. key_metrics：提炼 0–3 个极简关键指标胶囊（每个 ≤ 16 字，如 "SWE-bench 74.2%"、"Apache-2.0"、"128K 上下文"、"WebGPU 加速"）；若无明确数据或规格可返回空数组 []。
5. tags：2–4 个精准中文或通用英文技术标签（如 "推理模型", "MCP", "vLLM", "SOTA刷新", "端侧AI"）。
6. 维度可复核微调：每个事件的 dimension 必须严格为 "model_release" | "model_capability" | "open_source" | "tech_standard" 之一。
7. 今日全局总览：
   - headline_theme：今日 AI 圈主线一句话（15–35 字，将用于桌面推送通知）。
   - executive_summary：140–240 字的当日全局趋势与脉络洞察，串联今天最关键的几大动向。
   - top_highlights：选出今日最值得优先看的 3–5 个 cluster_id，并各给出一句不超过 30 字的推荐理由。

必须严格只返回一个合法 JSON 对象，Schema 如下：
{
  "headline_theme": "string",
  "executive_summary": "string",
  "top_highlights": [
    { "cluster_id": "c1", "reason": "一句话推荐理由" }
  ],
  "events": [
    {
      "cluster_id": "c1",
      "dimension": "model_release",
      "tier": "S",
      "score": 95,
      "zh_title": "string",
      "en_title": "string or null",
      "summary_what": "string",
      "summary_why": "string",
      "summary_impact": "string",
      "key_metrics": ["string"],
      "tags": ["string"]
    }
  ]
}"#
    .to_string();

    let payload: Vec<serde_json::Value> = clusters
        .iter()
        .map(|c| {
            let srcs: Vec<serde_json::Value> = c
                .items
                .iter()
                .map(|it| {
                    json!({
                        "source": it.source_name,
                        "title": it.title,
                        "url": it.canonical_url,
                        "published_at": it.published_at,
                        "excerpt": collapse_and_truncate(&it.excerpt, 850),
                        "metrics": it.metrics,
                    })
                })
                .collect();
            json!({
                "cluster_id": c.cluster_id,
                "suggested_dimension": c.dimension.as_str(),
                "suggested_tier": c.tier,
                "suggested_score": c.score,
                "sources": srcs,
            })
        })
        .collect();

    let user = format!(
        "今天是 {}。请基于以下 {} 个已聚类的一手 AI 事件生成今日中文研报（events 数组必须完整覆盖所有 cluster_id）：\n\n{}",
        briefing_date,
        payload.len(),
        serde_json::to_string(&payload).unwrap_or_default()
    );

    (system, user)
}
