import { create } from "zustand";
import { api } from "../api/tauri";
import type {
  AppSettings,
  BriefingDateSummary,
  DailyBriefing,
  NavTab,
  PipelineProgress,
  PipelineRun,
  Source,
} from "../types";

export interface ToastNotice {
  id: number;
  kind: "success" | "error" | "info";
  text: string;
}

interface AppStore {
  activeTab: NavTab;
  setActiveTab: (tab: NavTab) => void;

  settings: AppSettings | null;
  sources: Source[];
  briefingDates: BriefingDateSummary[];
  currentBriefing: DailyBriefing | null;
  selectedDate: string | null;
  pipelineRuns: PipelineRun[];

  isLoadingInit: boolean;
  isPipelineRunning: boolean;
  pipelineProgress: PipelineProgress | null;
  pipelineError: string | null;

  notice: ToastNotice | null;
  showNotice: (kind: ToastNotice["kind"], text: string) => void;
  clearNotice: () => void;

  initApp: () => Promise<void>;
  refreshSettings: () => Promise<void>;
  updateSettings: (next: AppSettings) => Promise<AppSettings>;
  refreshSources: () => Promise<void>;
  refreshBriefingDates: () => Promise<void>;
  loadBriefingByDate: (date: string) => Promise<void>;
  refreshPipelineRuns: () => Promise<void>;

  triggerPipeline: (lookbackOverride?: number) => Promise<void>;
  cancelPipeline: () => Promise<void>;
  setPipelineProgress: (p: PipelineProgress) => void;

  markEventRead: (eventId: string, isRead: boolean) => Promise<void>;
  markAllRead: (date: string) => Promise<void>;
  toggleEventStar: (eventId: string) => Promise<boolean>;
}

let noticeTimer: ReturnType<typeof setTimeout> | null = null;

export const useAppStore = create<AppStore>((set, get) => ({
  activeTab: "today",
  setActiveTab: (tab) => set({ activeTab: tab }),

  settings: null,
  sources: [],
  briefingDates: [],
  currentBriefing: null,
  selectedDate: null,
  pipelineRuns: [],

  isLoadingInit: true,
  isPipelineRunning: false,
  pipelineProgress: null,
  pipelineError: null,

  notice: null,
  showNotice: (kind, text) => {
    if (noticeTimer) clearTimeout(noticeTimer);
    const id = Date.now();
    set({ notice: { id, kind, text } });
    noticeTimer = setTimeout(() => {
      if (get().notice?.id === id) {
        set({ notice: null });
      }
    }, 4200);
  },
  clearNotice: () => set({ notice: null }),

  initApp: async () => {
    set({ isLoadingInit: true });
    try {
      const [settings, sources, dates, latest, running, runs] = await Promise.all([
        api.getSettings(),
        api.listSources(),
        api.listBriefingDates(),
        api.getLatestBriefing(),
        api.isPipelineRunning(),
        api.getPipelineRuns(12),
      ]);
      set({
        settings,
        sources,
        briefingDates: dates,
        currentBriefing: latest,
        selectedDate: latest?.briefing_date ?? null,
        isPipelineRunning: running,
        pipelineRuns: runs,
        isLoadingInit: false,
      });
    } catch (err) {
      set({ isLoadingInit: false });
      get().showNotice("error", `初始化失败: ${String(err)}`);
    }
  },

  refreshSettings: async () => {
    const settings = await api.getSettings();
    set({ settings });
  },

  updateSettings: async (next) => {
    const saved = await api.saveSettings(next);
    set({ settings: saved });
    return saved;
  },

  refreshSources: async () => {
    const sources = await api.listSources();
    set({ sources });
  },

  refreshBriefingDates: async () => {
    const briefingDates = await api.listBriefingDates();
    set({ briefingDates });
  },

  loadBriefingByDate: async (date) => {
    const briefing = await api.getBriefingByDate(date);
    set({ currentBriefing: briefing, selectedDate: date });
  },

  refreshPipelineRuns: async () => {
    const pipelineRuns = await api.getPipelineRuns(15);
    set({ pipelineRuns });
  },

  triggerPipeline: async (lookbackOverride) => {
    if (get().isPipelineRunning) return;
    set({
      isPipelineRunning: true,
      pipelineError: null,
      pipelineProgress: {
        run_id: "",
        stage: "starting",
        message: "正在初始化采集引擎...",
        current: 0,
        total: 1,
        percent: 2,
      },
    });
    try {
      const briefing = await api.runDailyPipeline(lookbackOverride);
      const [dates, sources, runs] = await Promise.all([
        api.listBriefingDates(),
        api.listSources(),
        api.getPipelineRuns(15),
      ]);
      set({
        currentBriefing: briefing,
        selectedDate: briefing.briefing_date,
        briefingDates: dates,
        sources,
        pipelineRuns: runs,
        isPipelineRunning: false,
        pipelineError: null,
      });
      get().showNotice("success", `今日研报已更新，共精选 ${briefing.events.length} 条情报`);
    } catch (err) {
      const msg = String(err);
      const runs = await api.getPipelineRuns(15).catch(() => get().pipelineRuns);
      set({
        isPipelineRunning: false,
        pipelineError: msg,
        pipelineRuns: runs,
      });
      get().showNotice("error", msg);
    }
  },

  cancelPipeline: async () => {
    await api.cancelPipeline();
    get().showNotice("info", "已发送取消信号，正在停止任务...");
  },

  setPipelineProgress: (p) => {
    set({
      pipelineProgress: p,
      isPipelineRunning: p.stage !== "done" && p.stage !== "error",
    });
  },

  markEventRead: async (eventId, isRead) => {
    await api.markEventRead(eventId, isRead);
    const cur = get().currentBriefing;
    if (cur) {
      set({
        currentBriefing: {
          ...cur,
          events: cur.events.map((e) =>
            e.id === eventId ? { ...e, is_read: isRead } : e
          ),
        },
      });
    }
    void get().refreshBriefingDates();
  },

  markAllRead: async (date) => {
    await api.markAllReadForDate(date);
    const cur = get().currentBriefing;
    if (cur && cur.briefing_date === date) {
      set({
        currentBriefing: {
          ...cur,
          events: cur.events.map((e) => ({ ...e, is_read: true })),
        },
      });
    }
    void get().refreshBriefingDates();
    get().showNotice("success", "已将该日全部情报标记为已读");
  },

  toggleEventStar: async (eventId) => {
    const nextStar = await api.toggleEventStar(eventId);
    const cur = get().currentBriefing;
    if (cur) {
      set({
        currentBriefing: {
          ...cur,
          events: cur.events.map((e) =>
            e.id === eventId ? { ...e, is_starred: nextStar } : e
          ),
        },
      });
    }
    return nextStar;
  },
}));
