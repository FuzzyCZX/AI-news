use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    ModelRelease,
    ModelCapability,
    OpenSource,
    TechStandard,
}

impl Dimension {
    pub fn as_str(&self) -> &'static str {
        match self {
            Dimension::ModelRelease => "model_release",
            Dimension::ModelCapability => "model_capability",
            Dimension::OpenSource => "open_source",
            Dimension::TechStandard => "tech_standard",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "model_release" | "release" | "benchmark" => Dimension::ModelRelease,
            "model_capability" | "capability" | "paper" => Dimension::ModelCapability,
            "open_source" | "opensource" | "community" => Dimension::OpenSource,
            "tech_standard" | "standard" | "protocol" => Dimension::TechStandard,
            _ => Dimension::ModelCapability,
        }
    }

    pub fn zh_label(&self) -> &'static str {
        match self {
            Dimension::ModelRelease => "前沿模型发布 / 榜单刷新",
            Dimension::ModelCapability => "前沿模型最新能力",
            Dimension::OpenSource => "热门社区开源方案",
            Dimension::TechStandard => "各端技术标准更新",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Rss,
    GithubRelease,
    GithubTrending,
    HfPapers,
    HfTrending,
    Hn,
    Reddit,
}

impl SourceType {
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceType::Rss => "rss",
            SourceType::GithubRelease => "github_release",
            SourceType::GithubTrending => "github_trending",
            SourceType::HfPapers => "hf_papers",
            SourceType::HfTrending => "hf_trending",
            SourceType::Hn => "hn",
            SourceType::Reddit => "reddit",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "github_release" => SourceType::GithubRelease,
            "github_trending" => SourceType::GithubTrending,
            "hf_papers" => SourceType::HfPapers,
            "hf_trending" => SourceType::HfTrending,
            "hn" => SourceType::Hn,
            "reddit" => SourceType::Reddit,
            _ => SourceType::Rss,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tier {
    S,
    A,
    B,
}

impl Tier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Tier::S => "S",
            Tier::A => "A",
            Tier::B => "B",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_uppercase().as_str() {
            "S" => Tier::S,
            "A" => Tier::A,
            _ => Tier::B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    System,
    Manual,
    Direct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmProvider {
    Deepseek,
    Openai,
    Gemini,
    Anthropic,
    Siliconflow,
    Openrouter,
    Ollama,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub llm_provider: LlmProvider,
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_triage_model: Option<String>,
    pub llm_bypass_proxy: bool,
    pub llm_temperature: f32,
    pub max_daily_items: usize,
    pub lookback_hours: u32,
    pub push_enabled: bool,
    pub push_time: String,
    pub catchup_on_boot: bool,
    pub toast_enabled: bool,
    pub autostart_enabled: bool,
    pub close_to_tray: bool,
    pub proxy_mode: ProxyMode,
    pub proxy_url: String,
    pub theme: String,
    pub onboarding_completed: bool,
    #[serde(default)]
    pub has_api_key: bool,
    #[serde(default)]
    pub api_key_hint: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            llm_provider: LlmProvider::Deepseek,
            llm_base_url: "https://api.deepseek.com".to_string(),
            llm_model: "deepseek-flash".to_string(),
            llm_triage_model: None,
            llm_bypass_proxy: true,
            llm_temperature: 0.2,
            max_daily_items: 18,
            lookback_hours: 24,
            push_enabled: true,
            push_time: "09:00".to_string(),
            catchup_on_boot: true,
            toast_enabled: true,
            autostart_enabled: false,
            close_to_tray: true,
            proxy_mode: ProxyMode::System,
            proxy_url: String::new(),
            theme: "system".to_string(),
            onboarding_completed: false,
            has_api_key: false,
            api_key_hint: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub url: String,
    pub source_type: SourceType,
    pub default_dimension: Dimension,
    pub enabled: bool,
    pub is_preset: bool,
    pub description: String,
    pub config_json: serde_json::Value,
    pub last_fetched_at: Option<String>,
    pub last_status: Option<String>,
    pub last_error: Option<String>,
    pub last_item_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertSourceInput {
    pub id: Option<String>,
    pub name: String,
    pub url: String,
    pub source_type: SourceType,
    pub default_dimension: Dimension,
    pub enabled: bool,
    pub description: Option<String>,
    pub config_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub item_count: usize,
    pub sample_titles: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawItem {
    pub id: String,
    pub source_id: String,
    pub source_name: String,
    pub default_dimension: Dimension,
    pub canonical_url: String,
    pub external_id: Option<String>,
    pub title: String,
    pub excerpt: String,
    pub author: Option<String>,
    pub published_at: String,
    pub fetched_at: String,
    pub metrics: serde_json::Value,
    pub content_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventSourceLink {
    pub source_name: String,
    pub url: String,
    pub original_title: String,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopHighlight {
    pub event_id: String,
    pub zh_title: String,
    pub reason: String,
    pub dimension: Dimension,
    pub tier: Tier,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DimensionStats {
    pub model_release: usize,
    pub model_capability: usize,
    pub open_source: usize,
    pub tech_standard: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
}

impl TokenUsage {
    pub fn add(&mut self, other: &TokenUsage) {
        self.prompt_tokens += other.prompt_tokens;
        self.completion_tokens += other.completion_tokens;
        self.total_tokens += other.total_tokens;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsEvent {
    pub id: String,
    pub briefing_id: String,
    pub briefing_date: String,
    pub dimension: Dimension,
    pub tier: Tier,
    pub score: i32,
    pub zh_title: String,
    pub en_title: Option<String>,
    pub summary_what: String,
    pub summary_why: String,
    pub summary_impact: String,
    pub key_metrics: Vec<String>,
    pub tags: Vec<String>,
    pub is_read: bool,
    pub is_starred: bool,
    pub created_at: String,
    pub sources: Vec<EventSourceLink>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyBriefing {
    pub id: String,
    pub briefing_date: String,
    pub headline_theme: String,
    pub executive_summary: String,
    pub top_highlights: Vec<TopHighlight>,
    pub stats: DimensionStats,
    pub model_used: String,
    pub token_usage: TokenUsage,
    pub generated_at: String,
    pub events: Vec<NewsEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BriefingDateSummary {
    pub briefing_date: String,
    pub headline_theme: String,
    pub event_count: usize,
    pub unread_count: usize,
    pub s_tier_count: usize,
    pub generated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineProgress {
    pub run_id: String,
    pub stage: String,
    pub message: String,
    pub current: usize,
    pub total: usize,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineRun {
    pub id: String,
    pub trigger_type: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub status: String,
    pub fetched_count: usize,
    pub candidate_count: usize,
    pub published_count: usize,
    pub token_usage: TokenUsage,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchFilter {
    pub query: Option<String>,
    pub dimension: Option<Dimension>,
    pub tier: Option<Tier>,
    pub starred_only: Option<bool>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectivityProbeResult {
    pub target: String,
    pub label: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub status_code: Option<u16>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectivityReport {
    pub effective_proxy: Option<String>,
    pub llm_bypass_proxy: bool,
    pub probes: Vec<ConnectivityProbeResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub model: String,
    pub reply_preview: String,
    pub error: Option<String>,
}
