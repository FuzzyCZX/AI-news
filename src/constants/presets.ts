import type { Dimension, LlmProvider, SourceType, Tier } from "../types";

export interface DimensionMeta {
  id: Dimension;
  shortLabel: string;
  fullLabel: string;
  description: string;
  badgeClass: string;
  dotClass: string;
}

export const DIMENSIONS: DimensionMeta[] = [
  {
    id: "model_release",
    shortLabel: "模型发布与榜单",
    fullLabel: "前沿模型发布 / 测评分刷新",
    description: "新模型发布、上下文与定价变动、SOTA 榜单刷新",
    badgeClass:
      "bg-indigo-50 text-indigo-700 border-indigo-200 dark:bg-indigo-950/60 dark:text-indigo-300 dark:border-indigo-800/70",
    dotClass: "bg-indigo-500",
  },
  {
    id: "model_capability",
    shortLabel: "前沿能力与论文",
    fullLabel: "前沿模型最新能力",
    description: "深度推理、原生多模态、Agent 能力与高热论文",
    badgeClass:
      "bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-950/60 dark:text-emerald-300 dark:border-emerald-800/70",
    dotClass: "bg-emerald-500",
  },
  {
    id: "open_source",
    shortLabel: "热门开源方案",
    fullLabel: "AI 热门社区开源方案",
    description: "GitHub / HF 飙升项目、开源权重与推理框架发版",
    badgeClass:
      "bg-amber-50 text-amber-700 border-amber-200 dark:bg-amber-950/60 dark:text-amber-300 dark:border-amber-800/70",
    dotClass: "bg-amber-500",
  },
  {
    id: "tech_standard",
    shortLabel: "各端技术标准",
    fullLabel: "各端技术标准更新",
    description: "MCP / A2A 协议、WebGPU / WebNN、ONNX / MLX / LiteRT",
    badgeClass:
      "bg-sky-50 text-sky-700 border-sky-200 dark:bg-sky-950/60 dark:text-sky-300 dark:border-sky-800/70",
    dotClass: "bg-sky-500",
  },
];

export const DIMENSION_MAP: Record<Dimension, DimensionMeta> = DIMENSIONS.reduce(
  (acc, item) => {
    acc[item.id] = item;
    return acc;
  },
  {} as Record<Dimension, DimensionMeta>
);

export const TIER_META: Record<
  Tier,
  { label: string; badgeClass: string; shortLabel: string }
> = {
  S: {
    label: "S · 重磅",
    shortLabel: "重磅",
    badgeClass:
      "bg-rose-500/12 text-rose-600 border-rose-500/30 dark:bg-rose-500/20 dark:text-rose-300 dark:border-rose-500/40",
  },
  A: {
    label: "A · 重要",
    shortLabel: "重要",
    badgeClass:
      "bg-violet-500/12 text-violet-700 border-violet-500/30 dark:bg-violet-500/20 dark:text-violet-300 dark:border-violet-500/40",
  },
  B: {
    label: "B · 关注",
    shortLabel: "关注",
    badgeClass:
      "bg-slate-500/10 text-slate-600 border-slate-400/30 dark:bg-slate-500/20 dark:text-slate-300 dark:border-slate-500/30",
  },
};

export interface LlmProviderPreset {
  id: LlmProvider;
  label: string;
  badge?: string;
  baseUrl: string;
  defaultModel: string;
  suggestedModels: string[];
  defaultBypassProxy: boolean;
  requiresKey: boolean;
  keyHintUrl: string;
}

export const LLM_PROVIDER_PRESETS: LlmProviderPreset[] = [
  {
    id: "deepseek",
    label: "DeepSeek 官方",
    badge: "默认推荐",
    baseUrl: "https://api.deepseek.com",
    defaultModel: "deepseek-flash",
    suggestedModels: ["deepseek-flash", "deepseek-v4-pro"],
    defaultBypassProxy: true,
    requiresKey: true,
    keyHintUrl: "https://platform.deepseek.com/api_keys",
  },
  {
    id: "openai",
    label: "OpenAI",
    baseUrl: "https://api.openai.com/v1",
    defaultModel: "gpt-4o-mini",
    suggestedModels: ["gpt-4o-mini", "gpt-4.1-mini", "gpt-4.1"],
    defaultBypassProxy: false,
    requiresKey: true,
    keyHintUrl: "https://platform.openai.com/api-keys",
  },
  {
    id: "gemini",
    label: "Google Gemini (OpenAI 兼容)",
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai",
    defaultModel: "gemini-2.5-flash",
    suggestedModels: ["gemini-2.5-flash", "gemini-2.5-pro"],
    defaultBypassProxy: false,
    requiresKey: true,
    keyHintUrl: "https://aistudio.google.com/apikey",
  },
  {
    id: "anthropic",
    label: "Anthropic Claude",
    baseUrl: "https://api.anthropic.com",
    defaultModel: "claude-sonnet-4-20250514",
    suggestedModels: ["claude-sonnet-4-20250514", "claude-3-5-haiku-latest"],
    defaultBypassProxy: false,
    requiresKey: true,
    keyHintUrl: "https://console.anthropic.com/settings/keys",
  },
  {
    id: "siliconflow",
    label: "硅基流动 SiliconFlow",
    baseUrl: "https://api.siliconflow.cn/v1",
    defaultModel: "deepseek-ai/DeepSeek-V3",
    suggestedModels: ["deepseek-ai/DeepSeek-V3", "Qwen/Qwen2.5-72B-Instruct"],
    defaultBypassProxy: true,
    requiresKey: true,
    keyHintUrl: "https://cloud.siliconflow.cn/",
  },
  {
    id: "openrouter",
    label: "OpenRouter",
    baseUrl: "https://openrouter.ai/api/v1",
    defaultModel: "deepseek/deepseek-chat",
    suggestedModels: ["deepseek/deepseek-chat", "google/gemini-2.5-flash"],
    defaultBypassProxy: false,
    requiresKey: true,
    keyHintUrl: "https://openrouter.ai/keys",
  },
  {
    id: "ollama",
    label: "本地 Ollama（零成本离线）",
    baseUrl: "http://127.0.0.1:11434/v1",
    defaultModel: "qwen2.5:14b",
    suggestedModels: ["qwen2.5:14b", "deepseek-r1:14b", "llama3.1:8b"],
    defaultBypassProxy: true,
    requiresKey: false,
    keyHintUrl: "https://ollama.com/",
  },
  {
    id: "custom",
    label: "自定义 OpenAI 兼容网关",
    baseUrl: "",
    defaultModel: "",
    suggestedModels: [],
    defaultBypassProxy: true,
    requiresKey: true,
    keyHintUrl: "",
  },
];

export const SOURCE_TYPE_LABELS: Record<SourceType, string> = {
  rss: "RSS / Atom",
  github_release: "GitHub Release",
  github_trending: "GitHub Trending",
  hf_papers: "HF Daily Papers",
  hf_trending: "HF Trending",
  hn: "Hacker News",
  reddit: "Reddit",
};
