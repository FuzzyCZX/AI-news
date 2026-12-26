export type Dimension =
  | "model_release"
  | "model_capability"
  | "open_source"
  | "tech_standard";

export type SourceType =
  | "rss"
  | "github_release"
  | "github_trending"
  | "hf_papers"
  | "hf_trending"
  | "hn"
  | "reddit";

export type Tier = "S" | "A" | "B";

export type ProxyMode = "system" | "manual" | "direct";

export type LlmProvider =
  | "deepseek"
  | "openai"
  | "gemini"
  | "anthropic"
  | "siliconflow"
  | "openrouter"
  | "ollama"
  | "custom";

export interface AppSettings {
  llm_provider: LlmProvider;
  llm_base_url: string;
  llm_model: string;
  llm_triage_model: string | null;
  llm_bypass_proxy: boolean;
  llm_temperature: number;
  max_daily_items: number;
  lookback_hours: number;
  push_enabled: boolean;
  push_time: string;
  catchup_on_boot: boolean;
  toast_enabled: boolean;
  autostart_enabled: boolean;
  close_to_tray: boolean;
  proxy_mode: ProxyMode;
  proxy_url: string;
  theme: "system" | "light" | "dark";
  onboarding_completed: boolean;
  has_api_key: boolean;
  api_key_hint: string | null;
}

export interface Source {
  id: string;
  name: string;
  url: string;
  source_type: SourceType;
  default_dimension: Dimension;
  enabled: boolean;
  is_preset: boolean;
  description: string;
  config_json: Record<string, unknown>;
  last_fetched_at: string | null;
  last_status: string | null;
  last_error: string | null;
  last_item_count: number | null;
}

export interface UpsertSourceInput {
  id?: string | null;
  name: string;
  url: string;
  source_type: SourceType;
  default_dimension: Dimension;
  enabled: boolean;
  description?: string | null;
  config_json?: Record<string, unknown> | null;
}

export interface SourceTestResult {
  ok: boolean;
  latency_ms: number;
  item_count: number;
  sample_titles: string[];
  error: string | null;
}

export interface EventSourceLink {
  source_name: string;
  url: string;
  original_title: string;
  published_at: string | null;
}

export interface TopHighlight {
  event_id: string;
  zh_title: string;
  reason: string;
  dimension: Dimension;
  tier: Tier;
}

export interface DimensionStats {
  model_release: number;
  model_capability: number;
  open_source: number;
  tech_standard: number;
  total: number;
}

export interface TokenUsage {
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
}

export interface NewsEvent {
  id: string;
  briefing_id: string;
  briefing_date: string;
  dimension: Dimension;
  tier: Tier;
  score: number;
  zh_title: string;
  en_title: string | null;
  summary_what: string;
  summary_why: string;
  summary_impact: string;
  key_metrics: string[];
  tags: string[];
  is_read: boolean;
  is_starred: boolean;
  created_at: string;
  sources: EventSourceLink[];
}

export interface DailyBriefing {
  id: string;
  briefing_date: string;
  headline_theme: string;
  executive_summary: string;
  top_highlights: TopHighlight[];
  stats: DimensionStats;
  model_used: string;
  token_usage: TokenUsage;
  generated_at: string;
  events: NewsEvent[];
}

export interface BriefingDateSummary {
  briefing_date: string;
  headline_theme: string;
  event_count: number;
  unread_count: number;
  s_tier_count: number;
  generated_at: string;
}

export interface PipelineProgress {
  run_id: string;
  stage: string;
  message: string;
  current: number;
  total: number;
  percent: number;
}

export interface PipelineRun {
  id: string;
  trigger_type: string;
  started_at: string;
  finished_at: string | null;
  status: string;
  fetched_count: number;
  candidate_count: number;
  published_count: number;
  token_usage: TokenUsage;
  error_message: string | null;
}

export interface SearchFilter {
  query?: string | null;
  dimension?: Dimension | null;
  tier?: Tier | null;
  starred_only?: boolean | null;
  date_from?: string | null;
  date_to?: string | null;
  limit?: number | null;
}

export interface ConnectivityProbeResult {
  target: string;
  label: string;
  ok: boolean;
  latency_ms: number;
  status_code: number | null;
  detail: string;
}

export interface ConnectivityReport {
  effective_proxy: string | null;
  llm_bypass_proxy: boolean;
  probes: ConnectivityProbeResult[];
}

export interface LlmTestResult {
  ok: boolean;
  latency_ms: number;
  model: string;
  reply_preview: string;
  error: string | null;
}

export type NavTab = "today" | "archive" | "bookmarks" | "sources" | "settings";
