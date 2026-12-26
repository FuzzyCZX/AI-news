import {
  ArrowUpRight,
  Calendar,
  CheckCheck,
  Copy,
  Download,
  RefreshCw,
  Settings,
  Sparkles,
} from "lucide-react";
import { useMemo, useState } from "react";
import { api } from "../api/tauri";
import { NewsCard } from "../components/NewsCard";
import { PipelineBanner } from "../components/PipelineBanner";
import { DIMENSION_MAP, DIMENSIONS, TIER_META } from "../constants/presets";
import { useAppStore } from "../store/useAppStore";
import type { Dimension, Tier } from "../types";

export function TodayPage() {
  const {
    settings,
    sources,
    currentBriefing,
    briefingDates,
    selectedDate,
    loadBriefingByDate,
    isPipelineRunning,
    triggerPipeline,
    markAllRead,
    setActiveTab,
    showNotice,
  } = useAppStore();

  const [dimFilter, setDimFilter] = useState<Dimension | "all">("all");
  const [tierFilter, setTierFilter] = useState<Tier | "all">("all");
  const [unreadOnly, setUnreadOnly] = useState(false);

  const filteredEvents = useMemo(() => {
    if (!currentBriefing) return [];
    return currentBriefing.events.filter((ev) => {
      if (dimFilter !== "all" && ev.dimension !== dimFilter) return false;
      if (tierFilter !== "all" && ev.tier !== tierFilter) return false;
      if (unreadOnly && ev.is_read) return false;
      return true;
    });
  }, [currentBriefing, dimFilter, tierFilter, unreadOnly]);

  const unreadCount = useMemo(
    () => currentBriefing?.events.filter((e) => !e.is_read).length ?? 0,
    [currentBriefing]
  );

  const handleCopyFullMarkdown = async () => {
    if (!currentBriefing) return;
    try {
      const md = await api.exportBriefingMarkdown(currentBriefing.briefing_date);
      await navigator.clipboard.writeText(md);
      showNotice("success", "已复制当日完整 Markdown 研报到剪贴板");
    } catch (err) {
      showNotice("error", `复制失败: ${String(err)}`);
    }
  };

  const handleSaveMarkdownFile = async () => {
    if (!currentBriefing) return;
    try {
      const savedPath = await api.saveBriefingMarkdownFile(
        currentBriefing.briefing_date
      );
      if (savedPath) {
        showNotice("success", `已导出至 ${savedPath}`);
      }
    } catch (err) {
      showNotice("error", `导出文件失败: ${String(err)}`);
    }
  };

  const scrollToEvent = (eventId: string) => {
    setDimFilter("all");
    setTierFilter("all");
    setUnreadOnly(false);
    setTimeout(() => {
      const el = document.getElementById(`event-${eventId}`);
      if (el) {
        el.scrollIntoView({ behavior: "smooth", block: "center" });
        el.classList.add("ring-2", "ring-indigo-500");
        setTimeout(() => el.classList.remove("ring-2", "ring-indigo-500"), 1800);
      }
    }, 60);
  };

  const needsApiKey =
    settings && settings.llm_provider !== "ollama" && !settings.has_api_key;

  return (
    <div className="mx-auto max-w-5xl px-6 py-6">
      {/* Top Action Header */}
      <header className="mb-5 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <h2 className="text-xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
            每日 AI 研报
          </h2>
          {briefingDates.length > 0 && (
            <div className="relative flex items-center">
              <Calendar className="pointer-events-none absolute left-2.5 h-3.5 w-3.5 text-slate-400" />
              <select
                value={selectedDate ?? briefingDates[0]?.briefing_date ?? ""}
                onChange={(e) => void loadBriefingByDate(e.target.value)}
                className="rounded-lg border border-slate-200 bg-white py-1.5 pr-3 pl-8 font-mono text-xs font-medium text-slate-700 outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200"
              >
                {briefingDates.map((d) => (
                  <option key={d.briefing_date} value={d.briefing_date}>
                    {d.briefing_date}（{d.event_count} 条）
                  </option>
                ))}
              </select>
            </div>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {currentBriefing && unreadCount > 0 && (
            <button
              onClick={() => void markAllRead(currentBriefing.briefing_date)}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-600 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
            >
              <CheckCheck className="h-3.5 w-3.5" />
              全部已读
            </button>
          )}

          {currentBriefing && (
            <>
              <button
                onClick={() => void handleCopyFullMarkdown()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-600 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
                title="复制整份日报为 Markdown"
              >
                <Copy className="h-3.5 w-3.5" />
                复制 MD
              </button>
              <button
                onClick={() => void handleSaveMarkdownFile()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-600 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
                title="保存为本地 .md 文件"
              >
                <Download className="h-3.5 w-3.5" />
                导出
              </button>
            </>
          )}

          <button
            onClick={() => void triggerPipeline()}
            disabled={isPipelineRunning}
            className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-xs transition hover:bg-indigo-700 disabled:opacity-50"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${isPipelineRunning ? "animate-spin" : ""}`}
            />
            {isPipelineRunning ? "生成中..." : "立即刷新今日研报"}
          </button>
        </div>
      </header>

      <PipelineBanner />

      {/* Empty State */}
      {!currentBriefing ? (
        <div className="rounded-2xl border border-dashed border-slate-300 bg-white/80 p-10 text-center dark:border-slate-700 dark:bg-slate-900/60">
          <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-2xl bg-indigo-50 text-indigo-600 dark:bg-indigo-950/70 dark:text-indigo-400">
            <Sparkles className="h-6 w-6" />
          </div>
          <h3 className="mt-4 text-lg font-semibold text-slate-900 dark:text-slate-100">
            尚未生成 AI 每日研报
          </h3>
          <p className="mx-auto mt-2 max-w-lg text-sm text-slate-500 dark:text-slate-400">
            AI Pulse 将自动并发抓取全球 {sources.filter((s) => s.enabled).length} 个免费一手信源，通过 DeepSeek / LLM
            完成跨源去重、四大维度归类与中文结构化提炼。
          </p>

          <div className="mx-auto mt-6 grid max-w-2xl grid-cols-2 gap-3 text-left sm:grid-cols-4">
            {DIMENSIONS.map((d) => (
              <div
                key={d.id}
                className="rounded-xl border border-slate-200/80 bg-slate-50/70 p-3 dark:border-slate-800 dark:bg-slate-950/50"
              >
                <div className="flex items-center gap-1.5 text-xs font-semibold text-slate-800 dark:text-slate-200">
                  <span className={`h-2 w-2 rounded-full ${d.dotClass}`} />
                  {d.shortLabel}
                </div>
                <p className="mt-1 text-[11px] leading-relaxed text-slate-500 dark:text-slate-400">
                  {d.description}
                </p>
              </div>
            ))}
          </div>

          <div className="mt-7 flex items-center justify-center gap-3">
            {needsApiKey ? (
              <button
                onClick={() => setActiveTab("settings")}
                className="inline-flex items-center gap-2 rounded-xl bg-indigo-600 px-5 py-2.5 text-sm font-semibold text-white shadow-sm hover:bg-indigo-700"
              >
                <Settings className="h-4 w-4" />
                去配置 DeepSeek API Key
              </button>
            ) : (
              <>
                <button
                  onClick={() => void triggerPipeline(24)}
                  disabled={isPipelineRunning}
                  className="inline-flex items-center gap-2 rounded-xl bg-indigo-600 px-5 py-2.5 text-sm font-semibold text-white shadow-sm hover:bg-indigo-700 disabled:opacity-50"
                >
                  <Sparkles className="h-4 w-4" />
                  生成近 24 小时研报
                </button>
                <button
                  onClick={() => void triggerPipeline(48)}
                  disabled={isPipelineRunning}
                  className="inline-flex items-center gap-2 rounded-xl border border-slate-300 bg-white px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200"
                >
                  首次体验（抓取近 48 小时）
                </button>
              </>
            )}
          </div>
        </div>
      ) : (
        <>
          {/* Executive Summary Card */}
          <section className="mb-6 overflow-hidden rounded-2xl border border-indigo-200/70 bg-gradient-to-br from-white via-indigo-50/35 to-violet-50/40 p-5 shadow-xs dark:border-indigo-900/50 dark:from-slate-900 dark:via-indigo-950/25 dark:to-slate-900">
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-slate-500 dark:text-slate-400">
              <span className="inline-flex items-center gap-1.5 font-semibold text-indigo-600 dark:text-indigo-400">
                <Sparkles className="h-3.5 w-3.5" />
                今日 30 秒速览 · {currentBriefing.briefing_date}
              </span>
              <span className="font-mono text-[11px]">
                模型 {currentBriefing.model_used} ·{" "}
                {(currentBriefing.token_usage.total_tokens / 1000).toFixed(1)}k tokens
              </span>
            </div>

            <h3 className="mt-2.5 text-lg font-bold leading-snug text-slate-900 dark:text-white">
              {currentBriefing.headline_theme}
            </h3>

            <p className="mt-2 text-[13.5px] leading-relaxed text-slate-700 dark:text-slate-300">
              {currentBriefing.executive_summary}
            </p>

            {/* 4-Dimension Quick Stat Counters */}
            <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4">
              {DIMENSIONS.map((d) => {
                const count = currentBriefing.stats[d.id];
                const active = dimFilter === d.id;
                return (
                  <button
                    key={d.id}
                    onClick={() => setDimFilter(active ? "all" : d.id)}
                    className={`flex items-center justify-between rounded-xl border px-3 py-2 text-left transition ${
                      active
                        ? "border-indigo-500 bg-indigo-600 text-white shadow-xs"
                        : "border-slate-200/80 bg-white/85 hover:border-indigo-300 dark:border-slate-800 dark:bg-slate-900/80 dark:hover:border-indigo-700"
                    }`}
                  >
                    <span className="flex items-center gap-2 text-xs font-medium">
                      <span
                        className={`h-2 w-2 rounded-full ${
                          active ? "bg-white" : d.dotClass
                        }`}
                      />
                      <span className="truncate">{d.shortLabel}</span>
                    </span>
                    <span
                      className={`font-mono text-sm font-bold ${
                        active
                          ? "text-white"
                          : "text-slate-900 dark:text-slate-100"
                      }`}
                    >
                      {count}
                    </span>
                  </button>
                );
              })}
            </div>

            {/* Top Highlights */}
            {currentBriefing.top_highlights.length > 0 && (
              <div className="mt-4 border-t border-indigo-200/50 pt-3.5 dark:border-indigo-900/40">
                <div className="mb-2 text-[11.5px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                  必看精选
                </div>
                <div className="space-y-1.5">
                  {currentBriefing.top_highlights.map((h, idx) => (
                    <button
                      key={`${h.event_id}-${idx}`}
                      onClick={() => scrollToEvent(h.event_id)}
                      className="group flex w-full items-start justify-between gap-2 rounded-lg px-2 py-1.5 text-left text-xs transition hover:bg-white/80 dark:hover:bg-slate-800/70"
                    >
                      <div className="min-w-0 flex-1">
                        <span
                          className={`mr-1.5 inline-block rounded px-1.5 py-0.5 text-[10px] font-semibold ${TIER_META[h.tier].badgeClass}`}
                        >
                          {h.tier}
                        </span>
                        <span className="font-semibold text-slate-800 group-hover:text-indigo-600 dark:text-slate-100 dark:group-hover:text-indigo-400">
                          {h.zh_title}
                        </span>
                        <span className="mx-1.5 text-slate-300 dark:text-slate-600">
                          —
                        </span>
                        <span className="text-slate-600 dark:text-slate-400">
                          {h.reason}
                        </span>
                      </div>
                      <ArrowUpRight className="mt-0.5 h-3.5 w-3.5 shrink-0 text-slate-400 opacity-0 transition group-hover:opacity-100" />
                    </button>
                  ))}
                </div>
              </div>
            )}
          </section>

          {/* Filter Bar */}
          <div className="mb-4 flex flex-wrap items-center justify-between gap-2.5">
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                onClick={() => setDimFilter("all")}
                className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                  dimFilter === "all"
                    ? "bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900"
                    : "bg-white text-slate-600 hover:bg-slate-100 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
                }`}
              >
                全部精选 ({currentBriefing.events.length})
              </button>
              {DIMENSIONS.map((d) => (
                <button
                  key={d.id}
                  onClick={() => setDimFilter(d.id)}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                    dimFilter === d.id
                      ? "bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900"
                      : "bg-white text-slate-600 hover:bg-slate-100 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
                  }`}
                >
                  {d.shortLabel} ({currentBriefing.stats[d.id]})
                </button>
              ))}
            </div>

            <div className="flex items-center gap-2">
              <select
                value={tierFilter}
                onChange={(e) => setTierFilter(e.target.value as Tier | "all")}
                className="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-700 outline-none dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200"
              >
                <option value="all">全部等级</option>
                <option value="S">仅重磅 S</option>
                <option value="A">仅重要 A</option>
                <option value="B">仅关注 B</option>
              </select>

              <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-600 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300">
                <input
                  type="checkbox"
                  checked={unreadOnly}
                  onChange={(e) => setUnreadOnly(e.target.checked)}
                  className="rounded border-slate-300 text-indigo-600"
                />
                仅未读 ({unreadCount})
              </label>
            </div>
          </div>

          {/* Events List */}
          {filteredEvents.length === 0 ? (
            <div className="rounded-2xl border border-slate-200 bg-white p-10 text-center text-sm text-slate-500 dark:border-slate-800 dark:bg-slate-900/60">
              当前筛选条件下暂无条目
              {dimFilter !== "all" &&
                `（${DIMENSION_MAP[dimFilter].fullLabel}今日暂无满足筛选的更新）`}
              。
              <button
                onClick={() => {
                  setDimFilter("all");
                  setTierFilter("all");
                  setUnreadOnly(false);
                }}
                className="ml-2 font-medium text-indigo-600 hover:underline dark:text-indigo-400"
              >
                重置筛选
              </button>
            </div>
          ) : (
            <div className="space-y-3.5 pb-8">
              {filteredEvents.map((ev) => (
                <NewsCard key={ev.id} event={ev} />
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}
