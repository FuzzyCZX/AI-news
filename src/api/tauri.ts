import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  BriefingDateSummary,
  ConnectivityReport,
  DailyBriefing,
  LlmTestResult,
  NewsEvent,
  PipelineProgress,
  PipelineRun,
  SearchFilter,
  Source,
  SourceTestResult,
  UpsertSourceInput,
} from "../types";

export const api = {
  // Settings & Credentials
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_settings", { settings }),
  saveApiKey: (apiKey: string) =>
    invoke<AppSettings>("save_api_key", { apiKey }),
  clearApiKey: () => invoke<AppSettings>("clear_api_key"),
  testLlmConnection: (overrideSettings?: AppSettings, overrideApiKey?: string) =>
    invoke<LlmTestResult>("test_llm_connection", {
      overrideSettings: overrideSettings ?? null,
      overrideApiKey: overrideApiKey ?? null,
    }),
  testNetworkConnectivity: (overrideSettings?: AppSettings) =>
    invoke<ConnectivityReport>("test_network_connectivity", {
      overrideSettings: overrideSettings ?? null,
    }),

  // Sources
  listSources: () => invoke<Source[]>("list_sources"),
  upsertSource: (input: UpsertSourceInput) =>
    invoke<Source>("upsert_source", { input }),
  toggleSource: (id: string, enabled: boolean) =>
    invoke<void>("toggle_source", { id, enabled }),
  deleteSource: (id: string) => invoke<void>("delete_source", { id }),
  restorePresetSources: () => invoke<number>("restore_preset_sources"),
  testSource: (id: string) => invoke<SourceTestResult>("test_source", { id }),

  // Briefings & Events
  getBriefingByDate: (date: string) =>
    invoke<DailyBriefing | null>("get_briefing_by_date", { date }),
  getLatestBriefing: () => invoke<DailyBriefing | null>("get_latest_briefing"),
  listBriefingDates: () => invoke<BriefingDateSummary[]>("list_briefing_dates"),
  searchEvents: (filter: SearchFilter) =>
    invoke<NewsEvent[]>("search_events", { filter }),
  markEventRead: (eventId: string, isRead: boolean) =>
    invoke<void>("mark_event_read", { eventId, isRead }),
  markAllReadForDate: (date: string) =>
    invoke<void>("mark_all_read_for_date", { date }),
  toggleEventStar: (eventId: string) =>
    invoke<boolean>("toggle_event_star", { eventId }),
  exportBriefingMarkdown: (date: string) =>
    invoke<string>("export_briefing_markdown", { date }),
  saveBriefingMarkdownFile: (date: string) =>
    invoke<string | null>("save_briefing_markdown_file", { date }),

  // Pipeline
  runDailyPipeline: (lookbackOverride?: number) =>
    invoke<DailyBriefing>("run_daily_pipeline", {
      lookbackOverride: lookbackOverride ?? null,
    }),
  cancelPipeline: () => invoke<void>("cancel_pipeline"),
  isPipelineRunning: () => invoke<boolean>("is_pipeline_running"),
  getPipelineRuns: (limit?: number) =>
    invoke<PipelineRun[]>("get_pipeline_runs", { limit: limit ?? 15 }),

  // Desktop utilities
  sendTestNotification: () => invoke<void>("send_test_notification"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
  openDataDirectory: () => invoke<void>("open_data_directory"),

  // Events
  onPipelineProgress: (cb: (p: PipelineProgress) => void): Promise<UnlistenFn> =>
    listen<PipelineProgress>("pipeline://progress", (event) => cb(event.payload)),
  onBriefingUpdated: (cb: (date: string) => void): Promise<UnlistenFn> =>
    listen<string>("briefing://updated", (event) => cb(event.payload)),
};
