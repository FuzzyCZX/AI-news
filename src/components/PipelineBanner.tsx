import { AlertCircle, Loader2, RefreshCw, Settings, X } from "lucide-react";
import { useAppStore } from "../store/useAppStore";

export function PipelineBanner() {
  const {
    isPipelineRunning,
    pipelineProgress,
    pipelineError,
    cancelPipeline,
    triggerPipeline,
    setActiveTab,
  } = useAppStore();

  if (isPipelineRunning && pipelineProgress) {
    return (
      <div className="mb-5 rounded-xl border border-indigo-200/80 bg-indigo-50/70 p-4 dark:border-indigo-900/70 dark:bg-indigo-950/35">
        <div className="flex items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-2.5">
            <Loader2 className="h-4 w-4 shrink-0 animate-spin text-indigo-600 dark:text-indigo-400" />
            <span className="truncate text-sm font-medium text-indigo-950 dark:text-indigo-100">
              {pipelineProgress.message}
            </span>
          </div>
          <div className="flex shrink-0 items-center gap-3">
            <span className="font-mono text-xs font-semibold text-indigo-700 dark:text-indigo-300">
              {pipelineProgress.percent}%
            </span>
            <button
              onClick={() => void cancelPipeline()}
              className="inline-flex items-center gap-1 rounded-md border border-indigo-300/70 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 transition hover:bg-slate-50 dark:border-indigo-800 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
            >
              <X className="h-3.5 w-3.5" />
              取消
            </button>
          </div>
        </div>
        <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-indigo-200/70 dark:bg-indigo-900/60">
          <div
            className="h-full rounded-full bg-gradient-to-r from-indigo-600 to-violet-500 transition-all duration-300"
            style={{ width: `${Math.max(4, pipelineProgress.percent)}%` }}
          />
        </div>
      </div>
    );
  }

  if (pipelineError) {
    return (
      <div className="mb-5 flex flex-wrap items-start justify-between gap-3 rounded-xl border border-rose-200 bg-rose-50/80 p-4 text-sm text-rose-900 dark:border-rose-900/60 dark:bg-rose-950/30 dark:text-rose-200">
        <div className="flex min-w-0 flex-1 items-start gap-2.5">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-600 dark:text-rose-400" />
          <div className="min-w-0">
            <p className="font-medium">研报生成未完成</p>
            <p className="mt-0.5 break-words text-xs text-rose-700/90 dark:text-rose-300/90">
              {pipelineError}
            </p>
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <button
            onClick={() => setActiveTab("settings")}
            className="inline-flex items-center gap-1 rounded-lg border border-rose-300 bg-white px-2.5 py-1.5 text-xs font-medium text-rose-700 hover:bg-rose-50 dark:border-rose-800 dark:bg-slate-900 dark:text-rose-300"
          >
            <Settings className="h-3.5 w-3.5" />
            检查配置
          </button>
          <button
            onClick={() => void triggerPipeline()}
            className="inline-flex items-center gap-1 rounded-lg bg-rose-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-rose-700"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            重试
          </button>
        </div>
      </div>
    );
  }

  return null;
}
