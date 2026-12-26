import {
  CheckCircle2,
  FlaskConical,
  Github,
  Loader2,
  Plus,
  RotateCcw,
  Rss,
  Search,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { useMemo, useState } from "react";
import { api } from "../api/tauri";
import {
  DIMENSION_MAP,
  DIMENSIONS,
  SOURCE_TYPE_LABELS,
} from "../constants/presets";
import { useAppStore } from "../store/useAppStore";
import type {
  Dimension,
  Source,
  SourceTestResult,
  SourceType,
} from "../types";

export function SourcesPage() {
  const { sources, refreshSources, showNotice } = useAppStore();

  const [dimFilter, setDimFilter] = useState<Dimension | "all">("all");
  const [search, setSearch] = useState("");
  const [testingId, setTestingId] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<Record<string, SourceTestResult>>({});
  const [showAddModal, setShowAddModal] = useState(false);

  // Add source modal state
  const [addMode, setAddMode] = useState<"rss" | "github">("rss");
  const [newName, setNewName] = useState("");
  const [newUrl, setNewUrl] = useState("");
  const [newGithubRepo, setNewGithubRepo] = useState("");
  const [newDimension, setNewDimension] = useState<Dimension>("open_source");
  const [newDesc, setNewDesc] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return sources.filter((s) => {
      if (dimFilter !== "all" && s.default_dimension !== dimFilter) return false;
      if (
        q &&
        !s.name.toLowerCase().includes(q) &&
        !s.url.toLowerCase().includes(q) &&
        !s.description.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [sources, dimFilter, search]);

  const enabledCount = sources.filter((s) => s.enabled).length;

  const handleToggle = async (src: Source) => {
    await api.toggleSource(src.id, !src.enabled);
    await refreshSources();
  };

  const handleTest = async (src: Source) => {
    setTestingId(src.id);
    try {
      const res = await api.testSource(src.id);
      setTestResults((prev) => ({ ...prev, [src.id]: res }));
      await refreshSources();
    } catch (err) {
      setTestResults((prev) => ({
        ...prev,
        [src.id]: {
          ok: false,
          latency_ms: 0,
          item_count: 0,
          sample_titles: [],
          error: String(err),
        },
      }));
    } finally {
      setTestingId(null);
    }
  };

  const handleDelete = async (src: Source) => {
    await api.deleteSource(src.id);
    await refreshSources();
    showNotice("info", `已移除信源：${src.name}`);
  };

  const handleRestorePresets = async () => {
    const added = await api.restorePresetSources();
    await refreshSources();
    showNotice(
      "success",
      added > 0 ? `已恢复 ${added} 个默认免费预设信源` : "所有默认预设信源均已存在"
    );
  };

  const handleAddSource = async () => {
    let url = newUrl.trim();
    let name = newName.trim();
    let sourceType: SourceType = "rss";

    if (addMode === "github") {
      const slug = newGithubRepo
        .trim()
        .replace(/^https?:\/\/github\.com\//i, "")
        .replace(/\/+$/, "");
      if (!slug.includes("/")) {
        showNotice("error", "请输入形如 owner/repo 的 GitHub 仓库路径");
        return;
      }
      url = `https://github.com/${slug}/releases.atom`;
      if (!name) name = `${slug} Releases`;
      sourceType = "github_release";
    } else if (!url.startsWith("http://") && !url.startsWith("https://")) {
      showNotice("error", "请输入有效的 http(s):// RSS/Atom 地址");
      return;
    }

    if (!name) {
      showNotice("error", "请填写信源名称");
      return;
    }

    setSubmitting(true);
    try {
      await api.upsertSource({
        name,
        url,
        source_type: sourceType,
        default_dimension: newDimension,
        enabled: true,
        description: newDesc.trim() || "用户自定义免费信源",
      });
      await refreshSources();
      setShowAddModal(false);
      setNewName("");
      setNewUrl("");
      setNewGithubRepo("");
      setNewDesc("");
      showNotice("success", `已添加信源：${name}`);
    } catch (err) {
      showNotice("error", String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="mx-auto max-w-5xl px-6 py-6">
      <header className="mb-5 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
            <Rss className="h-5 w-5 text-indigo-500" />
            免费一手信源中心
          </h2>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            全部预设信源均为 100% 免费公开 RSS / Atom / 公共 API（已启用{" "}
            <strong className="text-slate-700 dark:text-slate-200">
              {enabledCount}
            </strong>{" "}
            / {sources.length} 个）
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => void handleRestorePresets()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            恢复默认源
          </button>
          <button
            onClick={() => setShowAddModal(true)}
            className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-indigo-700"
          >
            <Plus className="h-3.5 w-3.5" />
            新增自定义信源
          </button>
        </div>
      </header>

      {/* Filter Toolbar */}
      <div className="mb-4 flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            onClick={() => setDimFilter("all")}
            className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
              dimFilter === "all"
                ? "bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900"
                : "bg-white text-slate-600 hover:bg-slate-100 dark:bg-slate-900 dark:text-slate-300"
            }`}
          >
            全部 ({sources.length})
          </button>
          {DIMENSIONS.map((d) => {
            const count = sources.filter((s) => s.default_dimension === d.id).length;
            return (
              <button
                key={d.id}
                onClick={() => setDimFilter(d.id)}
                className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                  dimFilter === d.id
                    ? "bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900"
                    : "bg-white text-slate-600 hover:bg-slate-100 dark:bg-slate-900 dark:text-slate-300"
                }`}
              >
                {d.shortLabel} ({count})
              </button>
            );
          })}
        </div>

        <div className="relative w-60">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="筛选信源名称或 URL..."
            className="w-full rounded-lg border border-slate-200 bg-white py-1.5 pr-3 pl-8 text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-900"
          />
        </div>
      </div>

      {/* Sources List */}
      <div className="space-y-2.5 pb-8">
        {filtered.map((src) => {
          const dim = DIMENSION_MAP[src.default_dimension];
          const test = testResults[src.id];
          const isTesting = testingId === src.id;

          return (
            <div
              key={src.id}
              className={`rounded-xl border bg-white p-4 transition dark:bg-slate-900/75 ${
                src.enabled
                  ? "border-slate-200/90 dark:border-slate-800"
                  : "border-slate-200/60 opacity-65 dark:border-slate-800/60"
              }`}
            >
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                      {src.name}
                    </span>
                    <span
                      className={`rounded-full border px-2 py-0.5 text-[10.5px] font-medium ${dim.badgeClass}`}
                    >
                      {dim.shortLabel}
                    </span>
                    <span className="rounded bg-slate-100 px-1.5 py-0.5 font-mono text-[10.5px] text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                      {SOURCE_TYPE_LABELS[src.source_type]}
                    </span>
                    {src.last_status === "ok" && (
                      <span className="inline-flex items-center gap-1 text-[11px] text-emerald-600 dark:text-emerald-400">
                        <CheckCircle2 className="h-3 w-3" />
                        最近拉取 {src.last_item_count ?? 0} 条
                      </span>
                    )}
                    {src.last_status === "error" && (
                      <span
                        className="inline-flex items-center gap-1 text-[11px] text-rose-600 dark:text-rose-400"
                        title={src.last_error ?? ""}
                      >
                        <XCircle className="h-3 w-3" />
                        上次抓取失败
                      </span>
                    )}
                  </div>
                  <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                    {src.description}
                  </p>
                  <p className="mt-1 truncate font-mono text-[11px] text-slate-400">
                    {src.url}
                  </p>
                  {src.last_status === "error" && src.last_error && (
                    <p className="mt-1 text-[11px] text-rose-500">
                      错误：{src.last_error}
                    </p>
                  )}
                </div>

                <div className="flex shrink-0 items-center gap-2">
                  <button
                    onClick={() => void handleTest(src)}
                    disabled={isTesting}
                    className="inline-flex items-center gap-1 rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
                  >
                    {isTesting ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <FlaskConical className="h-3.5 w-3.5" />
                    )}
                    测试
                  </button>

                  <button
                    onClick={() => void handleToggle(src)}
                    className={`relative inline-flex h-6 w-11 items-center rounded-full transition-colors ${
                      src.enabled
                        ? "bg-indigo-600"
                        : "bg-slate-300 dark:bg-slate-700"
                    }`}
                    title={src.enabled ? "点击停用" : "点击启用"}
                  >
                    <span
                      className={`inline-block h-4 w-4 transform rounded-full bg-white transition-transform ${
                        src.enabled ? "translate-x-6" : "translate-x-1"
                      }`}
                    />
                  </button>

                  <button
                    onClick={() => void handleDelete(src)}
                    className="rounded-lg p-1.5 text-slate-400 hover:bg-rose-50 hover:text-rose-600 dark:hover:bg-rose-950/40"
                    title="移除该信源"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              </div>

              {/* Inline Test Result */}
              {test && (
                <div
                  className={`mt-3 rounded-lg p-2.5 text-xs ${
                    test.ok
                      ? "bg-emerald-50/80 text-emerald-900 dark:bg-emerald-950/30 dark:text-emerald-200"
                      : "bg-rose-50/80 text-rose-900 dark:bg-rose-950/30 dark:text-rose-200"
                  }`}
                >
                  <div className="flex items-center justify-between font-medium">
                    <span>
                      {test.ok
                        ? `连通正常 · 近 7 天抓取到 ${test.item_count} 条（${test.latency_ms}ms）`
                        : `测试失败（${test.latency_ms}ms）：${test.error}`}
                    </span>
                  </div>
                  {test.sample_titles.length > 0 && (
                    <ul className="mt-1.5 list-disc space-y-0.5 pl-4 text-[11.5px] opacity-90">
                      {test.sample_titles.map((t, i) => (
                        <li key={i} className="truncate">
                          {t}
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>

      {/* Add Source Modal */}
      {showAddModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4 backdrop-blur-xs">
          <div className="w-full max-w-lg rounded-2xl border border-slate-200 bg-white p-6 shadow-xl dark:border-slate-800 dark:bg-slate-900">
            <div className="mb-4 flex items-center justify-between">
              <h3 className="text-base font-semibold text-slate-900 dark:text-slate-100">
                新增自定义免费信源
              </h3>
              <button
                onClick={() => setShowAddModal(false)}
                className="rounded-lg p-1 text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="mb-4 grid grid-cols-2 gap-2">
              <button
                onClick={() => setAddMode("rss")}
                className={`flex items-center justify-center gap-1.5 rounded-xl border py-2 text-xs font-medium ${
                  addMode === "rss"
                    ? "border-indigo-500 bg-indigo-50 text-indigo-700 dark:bg-indigo-950/50 dark:text-indigo-300"
                    : "border-slate-200 text-slate-600 dark:border-slate-700 dark:text-slate-300"
                }`}
              >
                <Rss className="h-3.5 w-3.5" />
                RSS / Atom 订阅源
              </button>
              <button
                onClick={() => setAddMode("github")}
                className={`flex items-center justify-center gap-1.5 rounded-xl border py-2 text-xs font-medium ${
                  addMode === "github"
                    ? "border-indigo-500 bg-indigo-50 text-indigo-700 dark:bg-indigo-950/50 dark:text-indigo-300"
                    : "border-slate-200 text-slate-600 dark:border-slate-700 dark:text-slate-300"
                }`}
              >
                <Github className="h-3.5 w-3.5" />
                GitHub 仓库发版监控
              </button>
            </div>

            <div className="space-y-3">
              {addMode === "rss" ? (
                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
                    RSS / Atom URL
                  </label>
                  <input
                    value={newUrl}
                    onChange={(e) => setNewUrl(e.target.value)}
                    placeholder="https://example.com/feed.xml"
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                  />
                </div>
              ) : (
                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
                    GitHub 仓库（自动转换为零配额 releases.atom）
                  </label>
                  <input
                    value={newGithubRepo}
                    onChange={(e) => setNewGithubRepo(e.target.value)}
                    placeholder="例如：deepseek-ai/DeepSeek-R1"
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                  />
                </div>
              )}

              <div>
                <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
                  显示名称
                </label>
                <input
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  placeholder={
                    addMode === "github"
                      ? "留空则自动使用仓库名"
                      : "例如：Anthropic Engineering Blog"
                  }
                  className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                />
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
                  默认归属维度（LLM 仍会按实际内容智能复核）
                </label>
                <select
                  value={newDimension}
                  onChange={(e) => setNewDimension(e.target.value as Dimension)}
                  className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                >
                  {DIMENSIONS.map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.fullLabel}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
                  备注说明（可选）
                </label>
                <input
                  value={newDesc}
                  onChange={(e) => setNewDesc(e.target.value)}
                  placeholder="简要说明该信源关注的内容"
                  className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                />
              </div>
            </div>

            <div className="mt-5 flex justify-end gap-2">
              <button
                onClick={() => setShowAddModal(false)}
                className="rounded-lg px-3.5 py-2 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
              >
                取消
              </button>
              <button
                onClick={() => void handleAddSource()}
                disabled={submitting}
                className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700 disabled:opacity-50"
              >
                {submitting && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                确认添加
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
