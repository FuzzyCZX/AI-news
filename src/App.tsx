import { CheckCircle2, Info, Loader2, X, XCircle } from "lucide-react";
import { useEffect } from "react";
import { api } from "./api/tauri";
import { OnboardingModal } from "./components/OnboardingModal";
import { Sidebar } from "./components/Sidebar";
import { ArchivePage } from "./pages/ArchivePage";
import { SettingsPage } from "./pages/SettingsPage";
import { SourcesPage } from "./pages/SourcesPage";
import { TodayPage } from "./pages/TodayPage";
import { useAppStore } from "./store/useAppStore";

export default function App() {
  const {
    activeTab,
    settings,
    isLoadingInit,
    initApp,
    setPipelineProgress,
    loadBriefingByDate,
    refreshBriefingDates,
    refreshSources,
    notice,
    clearNotice,
  } = useAppStore();

  // Initialize data & subscribe to Tauri backend events
  useEffect(() => {
    void initApp();

    let unlistenProgress: (() => void) | undefined;
    let unlistenBriefing: (() => void) | undefined;

    void api.onPipelineProgress((p) => {
      setPipelineProgress(p);
    }).then((fn) => {
      unlistenProgress = fn;
    });

    void api.onBriefingUpdated((date) => {
      void loadBriefingByDate(date);
      void refreshBriefingDates();
      void refreshSources();
    }).then((fn) => {
      unlistenBriefing = fn;
    });

    return () => {
      unlistenProgress?.();
      unlistenBriefing?.();
    };
  }, [initApp, setPipelineProgress, loadBriefingByDate, refreshBriefingDates, refreshSources]);

  // Apply Light / Dark / System Theme
  useEffect(() => {
    const theme = settings?.theme ?? "system";
    const root = document.documentElement;
    const media = window.matchMedia("(prefers-color-scheme: dark)");

    const apply = () => {
      const useDark = theme === "dark" || (theme === "system" && media.matches);
      root.classList.toggle("dark", useDark);
    };

    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [settings?.theme]);

  if (isLoadingInit) {
    return (
      <div className="flex h-full w-full items-center justify-center bg-slate-50 text-slate-600 dark:bg-slate-950 dark:text-slate-300">
        <Loader2 className="mr-2.5 h-5 w-5 animate-spin text-indigo-600" />
        <span className="text-sm font-medium">正在启动 AI Pulse...</span>
      </div>
    );
  }

  return (
    <div className="flex h-full w-full overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <Sidebar />

      <main className="h-full min-w-0 flex-1 overflow-y-auto">
        {activeTab === "today" && <TodayPage />}
        {activeTab === "archive" && <ArchivePage mode="archive" />}
        {activeTab === "bookmarks" && <ArchivePage mode="bookmarks" />}
        {activeTab === "sources" && <SourcesPage />}
        {activeTab === "settings" && <SettingsPage />}
      </main>

      <OnboardingModal />

      {/* Floating In-App Toast Feedback */}
      {notice && (
        <div className="fixed right-5 bottom-5 z-50 flex max-w-md items-center gap-2.5 rounded-xl border border-slate-200 bg-white px-4 py-3 text-xs font-medium text-slate-800 shadow-lg dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100">
          {notice.kind === "success" && (
            <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-500" />
          )}
          {notice.kind === "error" && (
            <XCircle className="h-4 w-4 shrink-0 text-rose-500" />
          )}
          {notice.kind === "info" && (
            <Info className="h-4 w-4 shrink-0 text-indigo-500" />
          )}
          <span className="break-words">{notice.text}</span>
          <button
            onClick={clearNotice}
            className="ml-1 shrink-0 text-slate-400 hover:text-slate-600"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}
    </div>
  );
}
