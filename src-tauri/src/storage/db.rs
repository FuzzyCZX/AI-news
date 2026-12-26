use crate::models::{
    AppSettings, BriefingDateSummary, DailyBriefing, Dimension, DimensionStats, EventSourceLink,
    NewsEvent, PipelineRun, RawItem, SearchFilter, Source, SourceType, Tier, TokenUsage,
    TopHighlight, UpsertSourceInput,
};
use crate::storage::seed_sources::preset_sources;
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

pub struct Database {
    conn: Mutex<Connection>,
    db_path: PathBuf,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create DB directory {:?}", parent))?;
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("Failed to open SQLite database at {:?}", db_path))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;

        let db = Self {
            conn: Mutex::new(conn),
            db_path: db_path.to_path_buf(),
        };
        db.migrate()?;
        db.seed_presets_if_needed()?;
        Ok(db)
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS sources (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                url TEXT NOT NULL,
                source_type TEXT NOT NULL,
                default_dimension TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                is_preset INTEGER NOT NULL DEFAULT 0,
                description TEXT NOT NULL DEFAULT '',
                config_json TEXT NOT NULL DEFAULT '{}',
                last_fetched_at TEXT,
                last_status TEXT,
                last_error TEXT,
                last_item_count INTEGER
            );

            CREATE TABLE IF NOT EXISTS raw_items (
                id TEXT PRIMARY KEY,
                source_id TEXT NOT NULL,
                source_name TEXT NOT NULL,
                default_dimension TEXT NOT NULL,
                canonical_url TEXT NOT NULL UNIQUE,
                external_id TEXT,
                title TEXT NOT NULL,
                excerpt TEXT NOT NULL DEFAULT '',
                author TEXT,
                published_at TEXT NOT NULL,
                fetched_at TEXT NOT NULL,
                metrics_json TEXT NOT NULL DEFAULT '{}',
                content_hash TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_raw_items_published ON raw_items(published_at);
            CREATE INDEX IF NOT EXISTS idx_raw_items_source ON raw_items(source_id);

            CREATE TABLE IF NOT EXISTS daily_briefings (
                id TEXT PRIMARY KEY,
                briefing_date TEXT NOT NULL UNIQUE,
                headline_theme TEXT NOT NULL,
                executive_summary TEXT NOT NULL,
                top_highlights_json TEXT NOT NULL DEFAULT '[]',
                stats_json TEXT NOT NULL DEFAULT '{}',
                model_used TEXT NOT NULL DEFAULT '',
                token_usage_json TEXT NOT NULL DEFAULT '{}',
                generated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS news_events (
                id TEXT PRIMARY KEY,
                briefing_id TEXT NOT NULL,
                briefing_date TEXT NOT NULL,
                dimension TEXT NOT NULL,
                tier TEXT NOT NULL,
                score INTEGER NOT NULL DEFAULT 50,
                zh_title TEXT NOT NULL,
                en_title TEXT,
                summary_what TEXT NOT NULL,
                summary_why TEXT NOT NULL,
                summary_impact TEXT NOT NULL,
                key_metrics_json TEXT NOT NULL DEFAULT '[]',
                tags_json TEXT NOT NULL DEFAULT '[]',
                is_read INTEGER NOT NULL DEFAULT 0,
                is_starred INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                FOREIGN KEY (briefing_id) REFERENCES daily_briefings(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_news_events_date ON news_events(briefing_date);
            CREATE INDEX IF NOT EXISTS idx_news_events_dim ON news_events(dimension);
            CREATE INDEX IF NOT EXISTS idx_news_events_starred ON news_events(is_starred);

            CREATE TABLE IF NOT EXISTS event_sources (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                event_id TEXT NOT NULL,
                source_name TEXT NOT NULL,
                url TEXT NOT NULL,
                original_title TEXT NOT NULL,
                published_at TEXT,
                FOREIGN KEY (event_id) REFERENCES news_events(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_event_sources_event ON event_sources(event_id);
            CREATE INDEX IF NOT EXISTS idx_event_sources_url ON event_sources(url);

            CREATE VIRTUAL TABLE IF NOT EXISTS news_events_fts USING fts5(
                event_id UNINDEXED,
                zh_title,
                en_title,
                summary_what,
                summary_why,
                summary_impact,
                tags_text,
                tokenize='trigram'
            );

            CREATE TRIGGER IF NOT EXISTS trg_news_events_ai AFTER INSERT ON news_events BEGIN
                INSERT INTO news_events_fts(event_id, zh_title, en_title, summary_what, summary_why, summary_impact, tags_text)
                VALUES (NEW.id, NEW.zh_title, COALESCE(NEW.en_title, ''), NEW.summary_what, NEW.summary_why, NEW.summary_impact, NEW.tags_json);
            END;

            CREATE TRIGGER IF NOT EXISTS trg_news_events_ad AFTER DELETE ON news_events BEGIN
                DELETE FROM news_events_fts WHERE event_id = OLD.id;
            END;

            CREATE TRIGGER IF NOT EXISTS trg_news_events_au AFTER UPDATE OF zh_title, en_title, summary_what, summary_why, summary_impact, tags_json ON news_events BEGIN
                DELETE FROM news_events_fts WHERE event_id = OLD.id;
                INSERT INTO news_events_fts(event_id, zh_title, en_title, summary_what, summary_why, summary_impact, tags_text)
                VALUES (NEW.id, NEW.zh_title, COALESCE(NEW.en_title, ''), NEW.summary_what, NEW.summary_why, NEW.summary_impact, NEW.tags_json);
            END;

            CREATE TABLE IF NOT EXISTS pipeline_runs (
                id TEXT PRIMARY KEY,
                trigger_type TEXT NOT NULL,
                started_at TEXT NOT NULL,
                finished_at TEXT,
                status TEXT NOT NULL,
                fetched_count INTEGER NOT NULL DEFAULT 0,
                candidate_count INTEGER NOT NULL DEFAULT 0,
                published_count INTEGER NOT NULL DEFAULT 0,
                token_usage_json TEXT NOT NULL DEFAULT '{}',
                error_message TEXT
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            "#,
        )?;
        Ok(())
    }

    fn seed_presets_if_needed(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let existing_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM sources", [], |r| r.get(0))?;
        if existing_count > 0 {
            return Ok(());
        }
        for s in preset_sources() {
            conn.execute(
                "INSERT OR IGNORE INTO sources (id, name, url, source_type, default_dimension, enabled, is_preset, description, config_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    s.id,
                    s.name,
                    s.url,
                    s.source_type.as_str(),
                    s.default_dimension.as_str(),
                    if s.enabled { 1 } else { 0 },
                    1,
                    s.description,
                    serde_json::to_string(&s.config_json)?,
                ],
            )?;
        }
        Ok(())
    }

    pub fn restore_missing_presets(&self) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let mut added = 0usize;
        for s in preset_sources() {
            let changed = conn.execute(
                "INSERT OR IGNORE INTO sources (id, name, url, source_type, default_dimension, enabled, is_preset, description, config_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    s.id,
                    s.name,
                    s.url,
                    s.source_type.as_str(),
                    s.default_dimension.as_str(),
                    if s.enabled { 1 } else { 0 },
                    1,
                    s.description,
                    serde_json::to_string(&s.config_json)?,
                ],
            )?;
            added += changed;
        }
        Ok(added)
    }

    // =========================================================================
    // Settings
    // =========================================================================

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = 'main'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let settings = match raw {
            Some(json_str) => serde_json::from_str::<AppSettings>(&json_str).unwrap_or_default(),
            None => AppSettings::default(),
        };
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let mut to_store = settings.clone();
        // Never persist computed key flags into SQLite
        to_store.has_api_key = false;
        to_store.api_key_hint = None;
        let json_str = serde_json::to_string(&to_store)?;
        conn.execute(
            "INSERT INTO app_settings (key, value_json) VALUES ('main', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![json_str],
        )?;
        Ok(())
    }

    // =========================================================================
    // Sources
    // =========================================================================

    pub fn list_sources(&self) -> Result<Vec<Source>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, url, source_type, default_dimension, enabled, is_preset, description, config_json, last_fetched_at, last_status, last_error, last_item_count
             FROM sources ORDER BY default_dimension, is_preset DESC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let source_type_s: String = row.get(3)?;
            let dim_s: String = row.get(4)?;
            let cfg_s: String = row.get(8)?;
            Ok(Source {
                id: row.get(0)?,
                name: row.get(1)?,
                url: row.get(2)?,
                source_type: SourceType::from_str_loose(&source_type_s),
                default_dimension: Dimension::from_str_loose(&dim_s),
                enabled: row.get::<_, i64>(5)? != 0,
                is_preset: row.get::<_, i64>(6)? != 0,
                description: row.get(7)?,
                config_json: serde_json::from_str(&cfg_s).unwrap_or_else(|_| serde_json::json!({})),
                last_fetched_at: row.get(9)?,
                last_status: row.get(10)?,
                last_error: row.get(11)?,
                last_item_count: row.get(12)?,
            })
        })?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    pub fn get_source(&self, id: &str) -> Result<Option<Source>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, name, url, source_type, default_dimension, enabled, is_preset, description, config_json, last_fetched_at, last_status, last_error, last_item_count
             FROM sources WHERE id = ?1",
            params![id],
            |row| {
                let source_type_s: String = row.get(3)?;
                let dim_s: String = row.get(4)?;
                let cfg_s: String = row.get(8)?;
                Ok(Source {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    url: row.get(2)?,
                    source_type: SourceType::from_str_loose(&source_type_s),
                    default_dimension: Dimension::from_str_loose(&dim_s),
                    enabled: row.get::<_, i64>(5)? != 0,
                    is_preset: row.get::<_, i64>(6)? != 0,
                    description: row.get(7)?,
                    config_json: serde_json::from_str(&cfg_s)
                        .unwrap_or_else(|_| serde_json::json!({})),
                    last_fetched_at: row.get(9)?,
                    last_status: row.get(10)?,
                    last_error: row.get(11)?,
                    last_item_count: row.get(12)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn upsert_source(&self, input: UpsertSourceInput) -> Result<Source> {
        let id = input
            .id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("custom-{}", Uuid::new_v4()));
        let cfg = input.config_json.unwrap_or_else(|| serde_json::json!({}));
        let desc = input.description.unwrap_or_default();

        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO sources (id, name, url, source_type, default_dimension, enabled, is_preset, description, config_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   url = excluded.url,
                   source_type = excluded.source_type,
                   default_dimension = excluded.default_dimension,
                   enabled = excluded.enabled,
                   description = excluded.description,
                   config_json = excluded.config_json",
                params![
                    id,
                    input.name.trim(),
                    input.url.trim(),
                    input.source_type.as_str(),
                    input.default_dimension.as_str(),
                    if input.enabled { 1 } else { 0 },
                    desc.trim(),
                    serde_json::to_string(&cfg)?,
                ],
            )?;
        }

        self.get_source(&id)?
            .ok_or_else(|| anyhow::anyhow!("Failed to load upserted source"))
    }

    pub fn toggle_source(&self, id: &str, enabled: bool) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE sources SET enabled = ?1 WHERE id = ?2",
            params![if enabled { 1 } else { 0 }, id],
        )?;
        Ok(())
    }

    pub fn delete_source(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM sources WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn update_source_health(
        &self,
        id: &str,
        fetched_at: &str,
        status: &str,
        error: Option<&str>,
        item_count: usize,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE sources
             SET last_fetched_at = ?1, last_status = ?2, last_error = ?3, last_item_count = ?4
             WHERE id = ?5",
            params![fetched_at, status, error, item_count as i64, id],
        )?;
        Ok(())
    }

    // =========================================================================
    // Raw Items & Dedup History
    // =========================================================================

    pub fn upsert_raw_items(&self, items: &[RawItem]) -> Result<usize> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let mut inserted = 0usize;
        for item in items {
            let changed = tx.execute(
                "INSERT INTO raw_items (id, source_id, source_name, default_dimension, canonical_url, external_id, title, excerpt, author, published_at, fetched_at, metrics_json, content_hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(canonical_url) DO UPDATE SET
                    excerpt = CASE WHEN length(excluded.excerpt) > length(raw_items.excerpt) THEN excluded.excerpt ELSE raw_items.excerpt END,
                    metrics_json = excluded.metrics_json,
                    fetched_at = excluded.fetched_at",
                params![
                    item.id,
                    item.source_id,
                    item.source_name,
                    item.default_dimension.as_str(),
                    item.canonical_url,
                    item.external_id,
                    item.title,
                    item.excerpt,
                    item.author,
                    item.published_at,
                    item.fetched_at,
                    serde_json::to_string(&item.metrics)?,
                    item.content_hash,
                ],
            )?;
            inserted += changed;
        }
        tx.commit()?;
        Ok(inserted)
    }

    /// Returns canonical URLs already published on OTHER briefing dates so yesterday's news never repeats.
    pub fn get_previously_published_urls(&self, exclude_date: &str) -> Result<HashSet<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT DISTINCT es.url
             FROM event_sources es
             INNER JOIN news_events ne ON ne.id = es.event_id
             WHERE ne.briefing_date != ?1",
        )?;
        let rows = stmt.query_map(params![exclude_date], |row| row.get::<_, String>(0))?;
        let mut set = HashSet::new();
        for r in rows {
            set.insert(r?);
        }
        Ok(set)
    }

    // =========================================================================
    // Daily Briefings & Events
    // =========================================================================

    pub fn save_daily_briefing(&self, briefing: &DailyBriefing) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        // Preserve user read/star states if regenerating today's briefing
        let mut preserved_flags: HashMap<String, (bool, bool)> = HashMap::new();
        {
            let mut stmt = tx.prepare(
                "SELECT es.url, ne.is_read, ne.is_starred
                 FROM event_sources es
                 INNER JOIN news_events ne ON ne.id = es.event_id
                 WHERE ne.briefing_date = ?1",
            )?;
            let rows = stmt.query_map(params![briefing.briefing_date], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)? != 0,
                    r.get::<_, i64>(2)? != 0,
                ))
            })?;
            for row in rows {
                let (url, is_read, is_starred) = row?;
                preserved_flags.insert(url, (is_read, is_starred));
            }
        }

        // Delete existing briefing for the same date (cascades to news_events & event_sources)
        tx.execute(
            "DELETE FROM daily_briefings WHERE briefing_date = ?1",
            params![briefing.briefing_date],
        )?;

        tx.execute(
            "INSERT INTO daily_briefings (id, briefing_date, headline_theme, executive_summary, top_highlights_json, stats_json, model_used, token_usage_json, generated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                briefing.id,
                briefing.briefing_date,
                briefing.headline_theme,
                briefing.executive_summary,
                serde_json::to_string(&briefing.top_highlights)?,
                serde_json::to_string(&briefing.stats)?,
                briefing.model_used,
                serde_json::to_string(&briefing.token_usage)?,
                briefing.generated_at,
            ],
        )?;

        for ev in &briefing.events {
            let mut is_read = ev.is_read;
            let mut is_starred = ev.is_starred;
            for src in &ev.sources {
                if let Some((prev_read, prev_star)) = preserved_flags.get(&src.url) {
                    is_read |= *prev_read;
                    is_starred |= *prev_star;
                }
            }

            tx.execute(
                "INSERT INTO news_events (id, briefing_id, briefing_date, dimension, tier, score, zh_title, en_title, summary_what, summary_why, summary_impact, key_metrics_json, tags_json, is_read, is_starred, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    ev.id,
                    briefing.id,
                    briefing.briefing_date,
                    ev.dimension.as_str(),
                    ev.tier.as_str(),
                    ev.score,
                    ev.zh_title,
                    ev.en_title,
                    ev.summary_what,
                    ev.summary_why,
                    ev.summary_impact,
                    serde_json::to_string(&ev.key_metrics)?,
                    serde_json::to_string(&ev.tags)?,
                    if is_read { 1 } else { 0 },
                    if is_starred { 1 } else { 0 },
                    ev.created_at,
                ],
            )?;

            for src in &ev.sources {
                tx.execute(
                    "INSERT INTO event_sources (event_id, source_name, url, original_title, published_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        ev.id,
                        src.source_name,
                        src.url,
                        src.original_title,
                        src.published_at,
                    ],
                )?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    pub fn has_briefing_for_date(&self, date: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM daily_briefings WHERE briefing_date = ?1",
            params![date],
            |r| r.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn get_briefing_by_date(&self, date: &str) -> Result<Option<DailyBriefing>> {
        let conn = self.conn.lock().unwrap();
        let header = conn
            .query_row(
                "SELECT id, briefing_date, headline_theme, executive_summary, top_highlights_json, stats_json, model_used, token_usage_json, generated_at
                 FROM daily_briefings WHERE briefing_date = ?1",
                params![date],
                |row| {
                    let highlights_s: String = row.get(4)?;
                    let stats_s: String = row.get(5)?;
                    let usage_s: String = row.get(7)?;
                    Ok(DailyBriefing {
                        id: row.get(0)?,
                        briefing_date: row.get(1)?,
                        headline_theme: row.get(2)?,
                        executive_summary: row.get(3)?,
                        top_highlights: serde_json::from_str::<Vec<TopHighlight>>(&highlights_s)
                            .unwrap_or_default(),
                        stats: serde_json::from_str::<DimensionStats>(&stats_s).unwrap_or_default(),
                        model_used: row.get(6)?,
                        token_usage: serde_json::from_str::<TokenUsage>(&usage_s)
                            .unwrap_or_default(),
                        generated_at: row.get(8)?,
                        events: Vec::new(),
                    })
                },
            )
            .optional()?;

        let Some(mut briefing) = header else {
            return Ok(None);
        };

        briefing.events = Self::load_events_for_briefing(&conn, &briefing.id)?;
        Ok(Some(briefing))
    }

    pub fn get_latest_briefing(&self) -> Result<Option<DailyBriefing>> {
        let latest_date: Option<String> = {
            let conn = self.conn.lock().unwrap();
            conn.query_row(
                "SELECT briefing_date FROM daily_briefings ORDER BY briefing_date DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?
        };
        match latest_date {
            Some(date) => self.get_briefing_by_date(&date),
            None => Ok(None),
        }
    }

    pub fn list_briefing_dates(&self) -> Result<Vec<BriefingDateSummary>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT
                db.briefing_date,
                db.headline_theme,
                db.generated_at,
                COUNT(ne.id) AS event_count,
                SUM(CASE WHEN ne.is_read = 0 THEN 1 ELSE 0 END) AS unread_count,
                SUM(CASE WHEN ne.tier = 'S' THEN 1 ELSE 0 END) AS s_tier_count
             FROM daily_briefings db
             LEFT JOIN news_events ne ON ne.briefing_id = db.id
             GROUP BY db.id
             ORDER BY db.briefing_date DESC
             LIMIT 90",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(BriefingDateSummary {
                briefing_date: row.get(0)?,
                headline_theme: row.get(1)?,
                generated_at: row.get(2)?,
                event_count: row.get::<_, i64>(3)? as usize,
                unread_count: row.get::<_, Option<i64>>(4)?.unwrap_or(0) as usize,
                s_tier_count: row.get::<_, Option<i64>>(5)?.unwrap_or(0) as usize,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    fn load_events_for_briefing(conn: &Connection, briefing_id: &str) -> Result<Vec<NewsEvent>> {
        let mut stmt = conn.prepare(
            "SELECT id, briefing_id, briefing_date, dimension, tier, score, zh_title, en_title, summary_what, summary_why, summary_impact, key_metrics_json, tags_json, is_read, is_starred, created_at
             FROM news_events
             WHERE briefing_id = ?1
             ORDER BY score DESC, created_at ASC",
        )?;
        let rows = stmt.query_map(params![briefing_id], Self::map_event_row)?;
        let mut events = Vec::new();
        for r in rows {
            events.push(r?);
        }
        Self::attach_sources(conn, &mut events)?;
        Ok(events)
    }

    fn map_event_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<NewsEvent> {
        let dim_s: String = row.get(3)?;
        let tier_s: String = row.get(4)?;
        let metrics_s: String = row.get(11)?;
        let tags_s: String = row.get(12)?;
        Ok(NewsEvent {
            id: row.get(0)?,
            briefing_id: row.get(1)?,
            briefing_date: row.get(2)?,
            dimension: Dimension::from_str_loose(&dim_s),
            tier: Tier::from_str_loose(&tier_s),
            score: row.get(5)?,
            zh_title: row.get(6)?,
            en_title: row.get(7)?,
            summary_what: row.get(8)?,
            summary_why: row.get(9)?,
            summary_impact: row.get(10)?,
            key_metrics: serde_json::from_str(&metrics_s).unwrap_or_default(),
            tags: serde_json::from_str(&tags_s).unwrap_or_default(),
            is_read: row.get::<_, i64>(13)? != 0,
            is_starred: row.get::<_, i64>(14)? != 0,
            created_at: row.get(15)?,
            sources: Vec::new(),
        })
    }

    fn attach_sources(conn: &Connection, events: &mut [NewsEvent]) -> Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        let mut stmt = conn.prepare(
            "SELECT source_name, url, original_title, published_at
             FROM event_sources WHERE event_id = ?1 ORDER BY id ASC",
        )?;
        for ev in events.iter_mut() {
            let rows = stmt.query_map(params![ev.id], |r| {
                Ok(EventSourceLink {
                    source_name: r.get(0)?,
                    url: r.get(1)?,
                    original_title: r.get(2)?,
                    published_at: r.get(3)?,
                })
            })?;
            for r in rows {
                ev.sources.push(r?);
            }
        }
        Ok(())
    }

    pub fn mark_event_read(&self, event_id: &str, is_read: bool) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE news_events SET is_read = ?1 WHERE id = ?2",
            params![if is_read { 1 } else { 0 }, event_id],
        )?;
        Ok(())
    }

    pub fn mark_all_read_for_date(&self, date: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE news_events SET is_read = 1 WHERE briefing_date = ?1",
            params![date],
        )?;
        Ok(())
    }

    pub fn toggle_event_star(&self, event_id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let current: i64 = conn.query_row(
            "SELECT is_starred FROM news_events WHERE id = ?1",
            params![event_id],
            |r| r.get(0),
        )?;
        let next = if current == 0 { 1 } else { 0 };
        conn.execute(
            "UPDATE news_events SET is_starred = ?1 WHERE id = ?2",
            params![next, event_id],
        )?;
        Ok(next != 0)
    }

    pub fn search_events(&self, filter: &SearchFilter) -> Result<Vec<NewsEvent>> {
        let conn = self.conn.lock().unwrap();
        let limit = filter.limit.unwrap_or(80).min(200) as i64;
        let query_str = filter
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty());

        let mut sql = String::from(
            "SELECT ne.id, ne.briefing_id, ne.briefing_date, ne.dimension, ne.tier, ne.score,
                    ne.zh_title, ne.en_title, ne.summary_what, ne.summary_why, ne.summary_impact,
                    ne.key_metrics_json, ne.tags_json, ne.is_read, ne.is_starred, ne.created_at
             FROM news_events ne ",
        );

        let mut conditions: Vec<String> = Vec::new();
        let mut bind_values: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(q) = query_str {
            let char_len = q.chars().count();
            if char_len >= 3 {
                // FTS5 trigram supports fast substring search for both CJK and English >= 3 chars
                let escaped = q.replace('"', "\"\"");
                let fts_match = format!("\"{}\"", escaped);
                sql.push_str("INNER JOIN news_events_fts fts ON fts.event_id = ne.id ");
                conditions.push("news_events_fts MATCH ?".to_string());
                bind_values.push(rusqlite::types::Value::Text(fts_match));
            } else {
                // Short 1-2 char query (e.g. "AI", "开源", "榜单"): reliable LIKE fallback
                let like = format!("%{}%", q);
                conditions.push(
                    "(ne.zh_title LIKE ? OR COALESCE(ne.en_title,'') LIKE ? OR ne.summary_what LIKE ? OR ne.summary_why LIKE ? OR ne.tags_json LIKE ?)"
                        .to_string(),
                );
                for _ in 0..5 {
                    bind_values.push(rusqlite::types::Value::Text(like.clone()));
                }
            }
        }

        if let Some(dim) = filter.dimension {
            conditions.push("ne.dimension = ?".to_string());
            bind_values.push(rusqlite::types::Value::Text(dim.as_str().to_string()));
        }
        if let Some(tier) = filter.tier {
            conditions.push("ne.tier = ?".to_string());
            bind_values.push(rusqlite::types::Value::Text(tier.as_str().to_string()));
        }
        if filter.starred_only.unwrap_or(false) {
            conditions.push("ne.is_starred = 1".to_string());
        }
        if let Some(ref df) = filter.date_from {
            if !df.trim().is_empty() {
                conditions.push("ne.briefing_date >= ?".to_string());
                bind_values.push(rusqlite::types::Value::Text(df.clone()));
            }
        }
        if let Some(ref dt) = filter.date_to {
            if !dt.trim().is_empty() {
                conditions.push("ne.briefing_date <= ?".to_string());
                bind_values.push(rusqlite::types::Value::Text(dt.clone()));
            }
        }

        if !conditions.is_empty() {
            sql.push_str("WHERE ");
            sql.push_str(&conditions.join(" AND "));
            sql.push(' ');
        }

        sql.push_str("ORDER BY ne.briefing_date DESC, ne.score DESC LIMIT ?");
        bind_values.push(rusqlite::types::Value::Integer(limit));

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind_values), Self::map_event_row)?;
        let mut events = Vec::new();
        for r in rows {
            events.push(r?);
        }
        Self::attach_sources(&conn, &mut events)?;
        Ok(events)
    }

    // =========================================================================
    // Pipeline Runs
    // =========================================================================

    pub fn create_pipeline_run(&self, id: &str, trigger_type: &str, started_at: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO pipeline_runs (id, trigger_type, started_at, status)
             VALUES (?1, ?2, ?3, 'running')",
            params![id, trigger_type, started_at],
        )?;
        Ok(())
    }

    pub fn finish_pipeline_run(
        &self,
        id: &str,
        finished_at: &str,
        status: &str,
        fetched_count: usize,
        candidate_count: usize,
        published_count: usize,
        token_usage: &TokenUsage,
        error_message: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE pipeline_runs
             SET finished_at = ?1, status = ?2, fetched_count = ?3, candidate_count = ?4, published_count = ?5, token_usage_json = ?6, error_message = ?7
             WHERE id = ?8",
            params![
                finished_at,
                status,
                fetched_count as i64,
                candidate_count as i64,
                published_count as i64,
                serde_json::to_string(token_usage)?,
                error_message,
                id,
            ],
        )?;
        Ok(())
    }

    pub fn list_pipeline_runs(&self, limit: usize) -> Result<Vec<PipelineRun>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, trigger_type, started_at, finished_at, status, fetched_count, candidate_count, published_count, token_usage_json, error_message
             FROM pipeline_runs ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            let usage_s: String = r.get(8)?;
            Ok(PipelineRun {
                id: r.get(0)?,
                trigger_type: r.get(1)?,
                started_at: r.get(2)?,
                finished_at: r.get(3)?,
                status: r.get(4)?,
                fetched_count: r.get::<_, i64>(5)? as usize,
                candidate_count: r.get::<_, i64>(6)? as usize,
                published_count: r.get::<_, i64>(7)? as usize,
                token_usage: serde_json::from_str(&usage_s).unwrap_or_default(),
                error_message: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_old_raw_items(&self, keep_days: i64) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let cutoff = (chrono::Utc::now() - chrono::Duration::days(keep_days)).to_rfc3339();
        let deleted = conn.execute(
            "DELETE FROM raw_items WHERE fetched_at < ?1",
            params![cutoff],
        )?;
        Ok(deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_migration_and_fts_cjk_search() {
        let tmp = std::env::temp_dir().join(format!("ai_pulse_test_{}.db", Uuid::new_v4()));
        let db = Database::open(&tmp).expect("open db");

        // Preset sources seeded
        let sources = db.list_sources().expect("list sources");
        assert!(sources.len() >= 30, "expected >= 30 curated free sources");

        // Save briefing + search CJK 2-char and 3+ char queries
        let briefing = DailyBriefing {
            id: "b1".into(),
            briefing_date: "2026-12-26".into(),
            headline_theme: "DeepSeek 新推理模型刷新开源榜单".into(),
            executive_summary: "今日前沿模型与端侧标准密集更新。".into(),
            top_highlights: vec![],
            stats: DimensionStats {
                model_release: 1,
                model_capability: 0,
                open_source: 0,
                tech_standard: 1,
                total: 2,
            },
            model_used: "deepseek-chat".into(),
            token_usage: TokenUsage {
                prompt_tokens: 1000,
                completion_tokens: 500,
                total_tokens: 1500,
            },
            generated_at: "2026-12-26T09:00:00+08:00".into(),
            events: vec![
                NewsEvent {
                    id: "ev1".into(),
                    briefing_id: "b1".into(),
                    briefing_date: "2026-12-26".into(),
                    dimension: Dimension::ModelRelease,
                    tier: Tier::S,
                    score: 96,
                    zh_title: "DeepSeek 发布新一代推理模型".into(),
                    en_title: Some("DeepSeek releases next-gen reasoning model".into()),
                    summary_what: "发布开源权重并在数学与代码基准刷新纪录。".into(),
                    summary_why: "SWE-bench 提升至 75%。".into(),
                    summary_impact: "可直接通过 vLLM 私有化部署。".into(),
                    key_metrics: vec!["SWE-bench 75%".into()],
                    tags: vec!["DeepSeek".into(), "SOTA刷新".into()],
                    is_read: false,
                    is_starred: false,
                    created_at: "2026-12-26T09:00:00+08:00".into(),
                    sources: vec![EventSourceLink {
                        source_name: "GitHub".into(),
                        url: "https://github.com/deepseek-ai/DeepSeek-V3".into(),
                        original_title: "DeepSeek Release".into(),
                        published_at: None,
                    }],
                },
                NewsEvent {
                    id: "ev2".into(),
                    briefing_id: "b1".into(),
                    briefing_date: "2026-12-26".into(),
                    dimension: Dimension::TechStandard,
                    tier: Tier::A,
                    score: 85,
                    zh_title: "MCP 协议发布流式传输新规范".into(),
                    en_title: Some("MCP Streamable HTTP Spec".into()),
                    summary_what: "官方规范更新远程工具调用机制。".into(),
                    summary_why: "降低长连接运维复杂度。".into(),
                    summary_impact: "Agent 客户端可统一升级。".into(),
                    key_metrics: vec![],
                    tags: vec!["MCP".into(), "协议标准".into()],
                    is_read: false,
                    is_starred: true,
                    created_at: "2026-12-26T09:00:00+08:00".into(),
                    sources: vec![],
                },
            ],
        };

        db.save_daily_briefing(&briefing).expect("save briefing");

        // 3+ char trigram FTS5 search
        let res_fts = db
            .search_events(&SearchFilter {
                query: Some("推理模型".into()),
                ..Default::default()
            })
            .expect("fts search");
        assert_eq!(res_fts.len(), 1);
        assert_eq!(res_fts[0].id, "ev1");

        // 2-char CJK LIKE fallback search
        let res_short = db
            .search_events(&SearchFilter {
                query: Some("规范".into()),
                ..Default::default()
            })
            .expect("short search");
        assert_eq!(res_short.len(), 1);
        assert_eq!(res_short[0].id, "ev2");

        // Star toggle
        let starred = db.toggle_event_star("ev1").expect("toggle star");
        assert!(starred);

        let _ = std::fs::remove_file(&tmp);
    }
}
