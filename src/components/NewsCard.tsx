import {
  Check,
  CheckCircle2,
  Copy,
  ExternalLink,
  Layers,
  Star,
} from "lucide-react";
import { useState } from "react";
import { api } from "../api/tauri";
import { DIMENSION_MAP, TIER_META } from "../constants/presets";
import { useAppStore } from "../store/useAppStore";
import type { NewsEvent } from "../types";

interface NewsCardProps {
  event: NewsEvent;
  showDate?: boolean;
  onStarChanged?: (eventId: string, starred: boolean) => void;
}

export function NewsCard({ event, showDate = false, onStarChanged }: NewsCardProps) {
  const { markEventRead, toggleEventStar, showNotice } = useAppStore();
  const [copied, setCopied] = useState(false);

  const dimMeta = DIMENSION_MAP[event.dimension];
  const tierMeta = TIER_META[event.tier];

  const handleOpenSource = async (url: string) => {
    try {
      await api.openExternalUrl(url);
      if (!event.is_read) {
        await markEventRead(event.id, true);
      }
    } catch (err) {
      showNotice("error", `打开链接失败: ${String(err)}`);
    }
  };

  const handleCopyMarkdown = async () => {
    const srcLinks = event.sources
      .map((s) => `[${s.source_name}](${s.url})`)
      .join(" | ");
    const md = [
      `### [${event.tier}] ${event.zh_title}`,
      event.en_title ? `*${event.en_title}*` : null,
      event.key_metrics.length > 0
        ? `- **关键指标**：${event.key_metrics.join(" · ")}`
        : null,
      `- **核心事实**：${event.summary_what}`,
      `- **技术突破**：${event.summary_why}`,
      `- **参考价值**：${event.summary_impact}`,
      srcLinks ? `- **信源**：${srcLinks}` : null,
    ]
      .filter(Boolean)
      .join("\n");

    try {
      await navigator.clipboard.writeText(md);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      showNotice("error", "复制到剪贴板失败");
    }
  };

  const handleStar = async () => {
    const next = await toggleEventStar(event.id);
    onStarChanged?.(event.id, next);
  };

  return (
    <article
      id={`event-${event.id}`}
      className={`group rounded-2xl border bg-white p-5 transition-all dark:bg-slate-900/80 ${
        event.is_read
          ? "border-slate-200/75 opacity-85 hover:opacity-100 dark:border-slate-800/70"
          : "border-slate-200/90 shadow-xs hover:border-indigo-300/80 hover:shadow-sm dark:border-slate-800 dark:hover:border-indigo-700/70"
      }`}
    >
      {/* Top Meta Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <span
            className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11.5px] font-medium ${dimMeta.badgeClass}`}
          >
            <span className={`h-1.5 w-1.5 rounded-full ${dimMeta.dotClass}`} />
            {dimMeta.shortLabel}
          </span>

          <span
            className={`inline-flex items-center rounded-full border px-2 py-0.5 text-[11px] font-semibold ${tierMeta.badgeClass}`}
          >
            {tierMeta.label}
          </span>

          {event.sources.length > 1 && (
            <span
              className="inline-flex items-center gap-1 rounded-full bg-slate-100 px-2 py-0.5 text-[11px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300"
              title="已由 LLM 自动聚类合并多个信源报道"
            >
              <Layers className="h-3 w-3" />
              {event.sources.length} 源合并
            </span>
          )}

          {showDate && (
            <span className="font-mono text-[11px] text-slate-400">
              {event.briefing_date}
            </span>
          )}
        </div>

        {/* Action buttons */}
        <div className="flex items-center gap-1">
          <button
            onClick={() => void markEventRead(event.id, !event.is_read)}
            className={`rounded-lg p-1.5 text-xs transition ${
              event.is_read
                ? "text-emerald-600 hover:bg-emerald-50 dark:text-emerald-400 dark:hover:bg-emerald-950/40"
                : "text-slate-400 hover:bg-slate-100 hover:text-slate-700 dark:hover:bg-slate-800 dark:hover:text-slate-200"
            }`}
            title={event.is_read ? "标为未读" : "标为已读"}
          >
            <CheckCircle2 className="h-4 w-4" />
          </button>

          <button
            onClick={() => void handleStar()}
            className={`rounded-lg p-1.5 transition ${
              event.is_starred
                ? "text-amber-500 hover:bg-amber-50 dark:hover:bg-amber-950/40"
                : "text-slate-400 hover:bg-slate-100 hover:text-amber-500 dark:hover:bg-slate-800"
            }`}
            title={event.is_starred ? "取消收藏" : "收藏此条"}
          >
            <Star
              className={`h-4 w-4 ${event.is_starred ? "fill-amber-400" : ""}`}
            />
          </button>

          <button
            onClick={() => void handleCopyMarkdown()}
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-slate-100 hover:text-slate-700 dark:hover:bg-slate-800 dark:hover:text-slate-200"
            title="复制此条为 Markdown"
          >
            {copied ? (
              <Check className="h-4 w-4 text-emerald-500" />
            ) : (
              <Copy className="h-4 w-4" />
            )}
          </button>
        </div>
      </div>

      {/* Title */}
      <div className="mt-3">
        <h3
          onClick={() => {
            if (event.sources[0]?.url) {
              void handleOpenSource(event.sources[0].url);
            }
          }}
          className="cursor-pointer text-[16.5px] font-semibold leading-snug text-slate-900 transition-colors hover:text-indigo-600 dark:text-slate-100 dark:hover:text-indigo-400"
        >
          {event.zh_title}
        </h3>
        {event.en_title && (
          <p className="mt-1 text-xs leading-relaxed text-slate-500 dark:text-slate-400">
            {event.en_title}
          </p>
        )}
      </div>

      {/* Key Metrics Pills */}
      {event.key_metrics.length > 0 && (
        <div className="mt-3 flex flex-wrap gap-1.5">
          {event.key_metrics.map((metric, i) => (
            <span
              key={i}
              className="rounded-md border border-indigo-200/70 bg-indigo-50/60 px-2 py-0.5 font-mono text-[11.5px] font-medium text-indigo-700 dark:border-indigo-800/60 dark:bg-indigo-950/40 dark:text-indigo-300"
            >
              {metric}
            </span>
          ))}
        </div>
      )}

      {/* 3-Part Structured Briefing */}
      <div className="mt-3.5 space-y-2 rounded-xl bg-slate-50/85 p-3.5 text-[13.5px] leading-relaxed dark:bg-slate-950/60">
        <div className="flex gap-2.5">
          <span className="mt-0.5 w-14 shrink-0 text-xs font-semibold text-slate-500 dark:text-slate-400">
            核心事实
          </span>
          <p className="text-slate-800 dark:text-slate-200">
            {event.summary_what}
          </p>
        </div>
        <div className="flex gap-2.5">
          <span className="mt-0.5 w-14 shrink-0 text-xs font-semibold text-indigo-600 dark:text-indigo-400">
            技术突破
          </span>
          <p className="text-slate-700 dark:text-slate-300">
            {event.summary_why}
          </p>
        </div>
        <div className="flex gap-2.5">
          <span className="mt-0.5 w-14 shrink-0 text-xs font-semibold text-emerald-600 dark:text-emerald-400">
            参考价值
          </span>
          <p className="text-slate-700 dark:text-slate-300">
            {event.summary_impact}
          </p>
        </div>
      </div>

      {/* Footer: Sources & Tags */}
      <div className="mt-3.5 flex flex-wrap items-center justify-between gap-2.5 border-t border-slate-100 pt-3 dark:border-slate-800/80">
        <div className="flex flex-wrap items-center gap-1.5">
          {event.sources.map((src, idx) => (
            <button
              key={`${src.url}-${idx}`}
              onClick={() => void handleOpenSource(src.url)}
              className="inline-flex items-center gap-1 rounded-lg border border-slate-200/90 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 transition hover:border-indigo-300 hover:bg-indigo-50/60 hover:text-indigo-700 dark:border-slate-700/80 dark:bg-slate-900 dark:text-slate-300 dark:hover:border-indigo-600 dark:hover:text-indigo-300"
              title={src.original_title}
            >
              <span>{src.source_name}</span>
              <ExternalLink className="h-3 w-3 opacity-70" />
            </button>
          ))}
        </div>

        {event.tags.length > 0 && (
          <div className="flex flex-wrap items-center gap-1.5">
            {event.tags.map((tag, i) => (
              <span
                key={i}
                className="rounded-md bg-slate-100 px-2 py-0.5 text-[11px] text-slate-500 dark:bg-slate-800/90 dark:text-slate-400"
              >
                #{tag}
              </span>
            ))}
          </div>
        )}
      </div>
    </article>
  );
}
