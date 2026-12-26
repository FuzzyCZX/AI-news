import {
  Archive,
  Bell,
  BellOff,
  Bookmark,
  Monitor,
  Moon,
  Newspaper,
  Rss,
  Settings,
  Sparkles,
  Sun,
} from "lucide-react";
import { useAppStore } from "../store/useAppStore";
import type { NavTab } from "../types";

export function Sidebar() {
  const {
    activeTab,
    setActiveTab,
    settings,
    updateSettings,
    currentBriefing,
    sources,
    isPipelineRunning,
  } = useAppStore();

  const unreadCount = currentBriefing
    ? currentBriefing.events.filter((e) => !e.is_read).length
    : 0;
  const enabledSources = sources.filter((s) => s.enabled).length;

  const navItems: {
    id: NavTab;
    label: string;
    icon: typeof Newspaper;
    badge?: string | number;
  }[] = [
    {
      id: "today",
      label: "今日研报",
      icon: Newspaper,
      badge: unreadCount > 0 ? unreadCount : undefined,
    },
    {
      id: "archive",
      label: "历史归档与检索",
      icon: Archive,
    },
    {
      id: "bookmarks",
      label: "我的收藏",
      icon: Bookmark,
    },
    {
      id: "sources",
      label: "信源中心",
      icon: Rss,
      badge: enabledSources > 0 ? enabledSources : undefined,
    },
    {
      id: "settings",
      label: "偏好与设置",
      icon: Settings,
    },
  ];

  const cycleTheme = async () => {
    if (!settings) return;
    const order: Array<"system" | "light" | "dark"> = ["system", "light", "dark"];
    const next = order[(order.indexOf(settings.theme) + 1) % order.length];
    await updateSettings({ ...settings, theme: next });
  };

  const ThemeIcon =
    settings?.theme === "dark"
      ? Moon
      : settings?.theme === "light"
        ? Sun
        : Monitor;
  const themeLabel =
    settings?.theme === "dark"
      ? "深色"
      : settings?.theme === "light"
        ? "浅色"
        : "跟随系统";

  return (
    <aside className="flex h-full w-60 shrink-0 flex-col border-r border-slate-200/80 bg-white/90 px-3 py-4 dark:border-slate-800/80 dark:bg-slate-950/70">
      {/* Brand header */}
      <div className="mb-6 flex items-center gap-2.5 px-2.5">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-indigo-600 via-violet-600 to-sky-500 text-white shadow-sm shadow-indigo-500/25">
          <Sparkles className="h-5 w-5" />
        </div>
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            <h1 className="truncate text-[15px] font-semibold tracking-tight text-slate-900 dark:text-slate-100">
              AI Pulse
            </h1>
            <span className="rounded bg-indigo-50 px-1.5 py-0.5 text-[10px] font-semibold text-indigo-600 dark:bg-indigo-950/80 dark:text-indigo-300">
              DAILY
            </span>
          </div>
          <p className="truncate text-[11px] text-slate-500 dark:text-slate-400">
            每日 AI 前沿技术情报
          </p>
        </div>
      </div>

      {/* Navigation */}
      <nav className="flex-1 space-y-1">
        {navItems.map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => setActiveTab(item.id)}
              className={`group flex w-full items-center justify-between rounded-lg px-3 py-2 text-[13.5px] font-medium transition-colors ${
                active
                  ? "bg-indigo-50/90 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300"
                  : "text-slate-600 hover:bg-slate-100/80 hover:text-slate-900 dark:text-slate-400 dark:hover:bg-slate-800/60 dark:hover:text-slate-100"
              }`}
            >
              <span className="flex items-center gap-2.5">
                <Icon
                  className={`h-4 w-4 ${
                    active
                      ? "text-indigo-600 dark:text-indigo-400"
                      : "text-slate-400 group-hover:text-slate-600 dark:text-slate-500 dark:group-hover:text-slate-300"
                  }`}
                />
                {item.label}
              </span>
              {item.badge !== undefined && (
                <span
                  className={`rounded-full px-1.5 py-0.5 text-[11px] font-semibold tabular-nums ${
                    active
                      ? "bg-indigo-600 text-white dark:bg-indigo-500"
                      : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300"
                  }`}
                >
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Bottom Status Card */}
      <div className="mt-4 space-y-2 border-t border-slate-200/80 pt-3 dark:border-slate-800/80">
        <div className="rounded-lg bg-slate-50 p-2.5 text-xs dark:bg-slate-900/80">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5 font-medium text-slate-700 dark:text-slate-300">
              {settings?.push_enabled ? (
                <Bell className="h-3.5 w-3.5 text-emerald-500" />
              ) : (
                <BellOff className="h-3.5 w-3.5 text-slate-400" />
              )}
              {settings?.push_enabled ? "定时推送已开启" : "定时推送已暂停"}
            </span>
            <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
              {settings?.push_time ?? "09:00"}
            </span>
          </div>
          <div className="mt-1.5 flex items-center justify-between text-[11px] text-slate-500 dark:text-slate-400">
            <span className="truncate">
              模型：{settings?.llm_model || "未配置"}
            </span>
            {isPipelineRunning && (
              <span className="inline-flex items-center gap-1 text-indigo-600 dark:text-indigo-400">
                <span className="h-1.5 w-1.5 animate-ping rounded-full bg-indigo-500" />
                运行中
              </span>
            )}
          </div>
        </div>

        <button
          onClick={() => void cycleTheme()}
          className="flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-xs text-slate-600 transition-colors hover:bg-slate-100 dark:text-slate-400 dark:hover:bg-slate-800/70"
          title="切换浅色 / 深色 / 跟随系统主题"
        >
          <span className="flex items-center gap-2">
            <ThemeIcon className="h-3.5 w-3.5" />
            外观主题
          </span>
          <span className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
            {themeLabel}
          </span>
        </button>
      </div>
    </aside>
  );
}
