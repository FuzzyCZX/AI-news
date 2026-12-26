import { Bookmark, Calendar, Loader2, Search, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api } from "../api/tauri";
import { NewsCard } from "../components/NewsCard";
import { DIMENSIONS } from "../constants/presets";
import { useAppStore } from "../store/useAppStore";
import type { Dimension, NewsEvent, Tier } from "../types";

interface ArchivePageProps {
  mode: "archive" | "bookmarks";
}

export function ArchivePage({ mode }: ArchivePageProps) {
  const { briefingDates, loadBriefingByDate, setActiveTab } = useAppStore();

  const [query, setQuery] = useState("");
  const [dimFilter, setDimFilter] = useState<Dimension | "all">("all");
  const [tierFilter, setTierFilter] = useState<Tier | "all">("all");
  const [selectedDay, setSelectedDay] = useState<string | null>(null);
  const [results, setResults] = useState<NewsEvent[]>([]);
  const [loading, setLoading] = useState(false);

  const runSearch = useCallback(async () => {
    setLoading(true);
    try {
      const items = await api.searchEvents({
        query: query.trim() || null,
        dimension: dimFilter === "all" ? null : dimFilter,
        tier: tierFilter === "all" ? null : tierFilter,
        starred_only: mode === "bookmarks" ? true : null,
        date_from: selectedDay,
        date_to: selectedDay,
        limit: 100,
      });
      setResults(items);
    } finally {
      setLoading(false);
    }
  }, [query, dimFilter, tierFilter, mode, selectedDay]);

  useEffect(() => {
    const timer = setTimeout(() => {
      void runSearch();
    }, 160);
    return () => clearTimeout(timer);
  }, [runSearch]);

  const handleOpenDayInToday = async (date: string) => {
    await loadBriefingByDate(date);
    setActiveTab("today");
  };

  return (
    <div className="mx-auto max-w-6xl px-6 py-6">
      <header className="mb-5 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
            {mode === "bookmarks" ? (
              <>
                <Bookmark className="h-5 w-5 text-amber-500" />
                我的收藏
              </>
            ) : (
              <>
                <Calendar className="h-5 w-5 text-indigo-500" />
                历史归档与全文检索
              </>
            )}
          </h2>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            {mode === "bookmarks"
              ? "已星标沉淀的重要模型发布、开源方案与技术标准"
              : "支持中英文关键词毫秒级检索全部历史每日研报（SQLite FTS5）"}
          </p>
        </div>
      </header>

      <div className="flex flex-col gap-5 lg:flex-row">
        {/* Left Date Sidebar for Archive Mode */}
        {mode === "archive" && (
          <aside className="w-full shrink-0 lg:w-64">
            <div className="rounded-2xl border border-slate-200/80 bg-white p-3 dark:border-slate-800 dark:bg-slate-900/70">
              <div className="mb-2 flex items-center justify-between px-2">
                <span className="text-xs font-semibold text-slate-600 dark:text-slate-300">
                  按日期归档 ({briefingDates.length})
                </span>
                {selectedDay && (
                  <button
                    onClick={() => setSelectedDay(null)}
                    className="text-[11px] text-indigo-600 hover:underline dark:text-indigo-400"
                  >
                    全部日期
                  </button>
                )}
              </div>

              {briefingDates.length === 0 ? (
                <p className="px-2 py-6 text-center text-xs text-slate-400">
                  暂无历史归档
                </p>
              ) : (
                <div className="max-h-[540px] space-y-1 overflow-y-auto pr-1">
                  {briefingDates.map((d) => {
                    const active = selectedDay === d.briefing_date;
                    return (
                      <div
                        key={d.briefing_date}
                        className={`rounded-xl border p-2.5 transition ${
                          active
                            ? "border-indigo-500 bg-indigo-50/70 dark:bg-indigo-950/40"
                            : "border-transparent hover:bg-slate-50 dark:hover:bg-slate-800/60"
                        }`}
                      >
                        <button
                          onClick={() =>
                            setSelectedDay(active ? null : d.briefing_date)
                          }
                          className="w-full text-left"
                        >
                          <div className="flex items-center justify-between">
                            <span className="font-mono text-xs font-semibold text-slate-800 dark:text-slate-200">
                              {d.briefing_date}
                            </span>
                            <span className="rounded-full bg-slate-100 px-1.5 py-0.5 text-[10.5px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                              {d.event_count} 条
                            </span>
                          </div>
                          <p className="mt-1 line-clamp-2 text-[11.5px] leading-snug text-slate-500 dark:text-slate-400">
                            {d.headline_theme}
                          </p>
                        </button>
                        <button
                          onClick={() => void handleOpenDayInToday(d.briefing_date)}
                          className="mt-1.5 text-[11px] font-medium text-indigo-600 hover:underline dark:text-indigo-400"
                        >
                          在研报视图打开 →
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </aside>
        )}

        {/* Right Search & Results Column */}
        <div className="min-w-0 flex-1">
          <div className="mb-4 flex flex-wrap items-center gap-2.5 rounded-2xl border border-slate-200/80 bg-white p-3 dark:border-slate-800 dark:bg-slate-900/70">
            <div className="relative min-w-[220px] flex-1">
              <Search className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-slate-400" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="搜索模型名、MCP、vLLM、SWE-bench 或任意中文关键词..."
                className="w-full rounded-xl border border-slate-200 bg-slate-50/70 py-2 pr-8 pl-9 text-sm outline-none focus:border-indigo-500 focus:bg-white dark:border-slate-700 dark:bg-slate-950 dark:focus:bg-slate-950"
              />
              {query && (
                <button
                  onClick={() => setQuery("")}
                  className="absolute top-1/2 right-2.5 -translate-y-1/2 text-slate-400 hover:text-slate-600"
                >
                  <X className="h-4 w-4" />
                </button>
              )}
            </div>

            <select
              value={dimFilter}
              onChange={(e) => setDimFilter(e.target.value as Dimension | "all")}
              className="rounded-xl border border-slate-200 bg-white px-3 py-2 text-xs text-slate-700 outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
            >
              <option value="all">全部维度</option>
              {DIMENSIONS.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.shortLabel}
                </option>
              ))}
            </select>

            <select
              value={tierFilter}
              onChange={(e) => setTierFilter(e.target.value as Tier | "all")}
              className="rounded-xl border border-slate-200 bg-white px-3 py-2 text-xs text-slate-700 outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
            >
              <option value="all">全部等级</option>
              <option value="S">S · 重磅</option>
              <option value="A">A · 重要</option>
              <option value="B">B · 关注</option>
            </select>
          </div>

          {loading ? (
            <div className="flex items-center justify-center py-16 text-sm text-slate-500">
              <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              检索中...
            </div>
          ) : results.length === 0 ? (
            <div className="rounded-2xl border border-slate-200 bg-white p-12 text-center text-sm text-slate-500 dark:border-slate-800 dark:bg-slate-900/60">
              {mode === "bookmarks"
                ? "暂无收藏的情报，在阅读研报时点击卡片右上角星标即可收藏。"
                : "未找到匹配的历史情报条目。"}
            </div>
          ) : (
            <div className="space-y-3.5 pb-8">
              <div className="text-xs text-slate-500 dark:text-slate-400">
                共找到 {results.length} 条记录
                {selectedDay && `（筛选日期：${selectedDay}）`}
              </div>
              {results.map((ev) => (
                <NewsCard
                  key={ev.id}
                  event={ev}
                  showDate
                  onStarChanged={(id, starred) => {
                    if (mode === "bookmarks" && !starred) {
                      setResults((prev) => prev.filter((item) => item.id !== id));
                    } else {
                      setResults((prev) =>
                        prev.map((item) =>
                          item.id === id ? { ...item, is_starred: starred } : item
                        )
                      );
                    }
                  }}
                />
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
