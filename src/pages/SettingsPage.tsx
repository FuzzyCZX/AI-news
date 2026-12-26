import {
  Activity,
  Bell,
  CheckCircle2,
  ExternalLink,
  FolderOpen,
  Globe,
  KeyRound,
  Loader2,
  Save,
  Trash2,
  Wifi,
  XCircle,
} from "lucide-react";
import { Fragment, useEffect, useState } from "react";
import { api } from "../api/tauri";
import { LLM_PROVIDER_PRESETS } from "../constants/presets";
import { useAppStore } from "../store/useAppStore";
import type {
  AppSettings,
  ConnectivityReport,
  LlmProvider,
  LlmTestResult,
  ProxyMode,
} from "../types";

export function SettingsPage() {
  const {
    settings,
    updateSettings,
    refreshSettings,
    pipelineRuns,
    refreshPipelineRuns,
    showNotice,
  } = useAppStore();

  const [draft, setDraft] = useState<AppSettings | null>(settings);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [saving, setSaving] = useState(false);

  const [testingLlm, setTestingLlm] = useState(false);
  const [llmResult, setLlmResult] = useState<LlmTestResult | null>(null);

  const [probingNet, setProbingNet] = useState(false);
  const [netReport, setNetReport] = useState<ConnectivityReport | null>(null);

  useEffect(() => {
    if (settings) setDraft(settings);
  }, [settings]);

  useEffect(() => {
    void refreshPipelineRuns();
  }, [refreshPipelineRuns]);

  if (!draft) return null;

  const currentPreset =
    LLM_PROVIDER_PRESETS.find((p) => p.id === draft.llm_provider) ??
    LLM_PROVIDER_PRESETS[0];

  const handleSelectProvider = (provider: LlmProvider) => {
    const preset = LLM_PROVIDER_PRESETS.find((p) => p.id === provider);
    if (!preset) return;
    setDraft({
      ...draft,
      llm_provider: provider,
      llm_base_url: preset.baseUrl || draft.llm_base_url,
      llm_model: preset.defaultModel || draft.llm_model,
      llm_bypass_proxy: preset.defaultBypassProxy,
    });
    setLlmResult(null);
  };

  const handleSaveAll = async () => {
    setSaving(true);
    try {
      if (apiKeyInput.trim()) {
        await api.saveApiKey(apiKeyInput.trim());
        setApiKeyInput("");
      }
      const saved = await updateSettings(draft);
      setDraft(saved);
      showNotice("success", "配置已保存生效");
    } catch (err) {
      showNotice("error", `保存失败: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const handleClearKey = async () => {
    await api.clearApiKey();
    await refreshSettings();
    showNotice("info", "已从 Windows 凭据管理器清除 API Key");
  };

  const handleTestLlm = async () => {
    setTestingLlm(true);
    setLlmResult(null);
    try {
      const res = await api.testLlmConnection(draft, apiKeyInput || undefined);
      setLlmResult(res);
    } catch (err) {
      setLlmResult({
        ok: false,
        latency_ms: 0,
        model: draft.llm_model,
        reply_preview: "",
        error: String(err),
      });
    } finally {
      setTestingLlm(false);
    }
  };

  const handleProbeNetwork = async () => {
    setProbingNet(true);
    try {
      const report = await api.testNetworkConnectivity(draft);
      setNetReport(report);
    } catch (err) {
      showNotice("error", `连通性检测失败: ${String(err)}`);
    } finally {
      setProbingNet(false);
    }
  };

  const handleTestToast = async () => {
    try {
      await api.sendTestNotification();
      showNotice("success", "已发送 Windows 系统通知，请留意右下角弹窗");
    } catch (err) {
      showNotice("error", `发送测试通知失败: ${String(err)}`);
    }
  };

  return (
    <div className="mx-auto max-w-4xl space-y-6 px-6 py-6 pb-12">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold tracking-tight text-slate-900 dark:text-slate-100">
            偏好与系统设置
          </h2>
          <p className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            配置 DeepSeek / LLM 研报引擎、每日推送日程、Windows 托盘自启与代理网络
          </p>
        </div>

        <button
          onClick={() => void handleSaveAll()}
          disabled={saving}
          className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow-xs hover:bg-indigo-700 disabled:opacity-50"
        >
          {saving ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <Save className="h-3.5 w-3.5" />
          )}
          保存全部设置
        </button>
      </header>

      {/* Section 1: LLM Provider */}
      <section className="rounded-2xl border border-slate-200/90 bg-white p-5 dark:border-slate-800 dark:bg-slate-900/75">
        <div className="mb-4 flex items-center gap-2">
          <KeyRound className="h-4 w-4 text-indigo-500" />
          <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
            LLM 研报引擎配置（默认推荐 DeepSeek）
          </h3>
        </div>

        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
          {LLM_PROVIDER_PRESETS.map((preset) => (
            <button
              key={preset.id}
              onClick={() => handleSelectProvider(preset.id)}
              className={`rounded-xl border px-3 py-2 text-left text-xs transition ${
                draft.llm_provider === preset.id
                  ? "border-indigo-500 bg-indigo-50/75 font-semibold text-indigo-700 dark:bg-indigo-950/50 dark:text-indigo-300"
                  : "border-slate-200 text-slate-700 hover:border-slate-300 dark:border-slate-700 dark:text-slate-300"
              }`}
            >
              <div className="truncate">{preset.label}</div>
              {preset.badge && (
                <span className="mt-0.5 inline-block text-[10px] text-indigo-500">
                  {preset.badge}
                </span>
              )}
            </button>
          ))}
        </div>

        <div className="mt-4 grid grid-cols-1 gap-3.5 sm:grid-cols-2">
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
              API Base URL
            </label>
            <input
              value={draft.llm_base_url}
              onChange={(e) =>
                setDraft({ ...draft, llm_base_url: e.target.value })
              }
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
            />
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
              主力模型名称
            </label>
            <input
              value={draft.llm_model}
              onChange={(e) =>
                setDraft({ ...draft, llm_model: e.target.value })
              }
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
            />
            {draft.llm_provider === "deepseek" && (
              <p className="mt-1 text-[11px] text-amber-600 dark:text-amber-400">
                DeepSeek 官方 API 模型名请填{" "}
                <code className="font-mono font-semibold">deepseek-flash</code>
                （V4.1-Flash）或{" "}
                <code className="font-mono font-semibold">deepseek-v4-pro</code>
                ，勿填版本号名称。
              </p>
            )}
            {currentPreset.suggestedModels.length > 0 && (
              <div className="mt-1.5 flex flex-wrap gap-1">
                {currentPreset.suggestedModels.map((m) => (
                  <button
                    key={m}
                    onClick={() => setDraft({ ...draft, llm_model: m })}
                    className="rounded bg-slate-100 px-1.5 py-0.5 font-mono text-[10.5px] text-slate-600 hover:bg-indigo-100 hover:text-indigo-700 dark:bg-slate-800 dark:text-slate-300"
                  >
                    {m}
                  </button>
                ))}
              </div>
            )}
          </div>

          <div>
            <div className="mb-1 flex items-center justify-between">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                API Key（Windows 凭据管理器加密存储）
              </label>
              {currentPreset.keyHintUrl && (
                <button
                  onClick={() =>
                    void api.openExternalUrl(currentPreset.keyHintUrl)
                  }
                  className="inline-flex items-center gap-0.5 text-[11px] text-indigo-600 hover:underline dark:text-indigo-400"
                >
                  申请 Key <ExternalLink className="h-3 w-3" />
                </button>
              )}
            </div>
            <div className="flex gap-1.5">
              <input
                type="password"
                value={apiKeyInput}
                onChange={(e) => setApiKeyInput(e.target.value)}
                placeholder={
                  draft.has_api_key
                    ? `已安全保存 (${draft.api_key_hint})，留空保持不变`
                    : currentPreset.requiresKey
                      ? "输入 sk-..."
                      : "本地 Ollama 无需填写"
                }
                className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
              />
              {draft.has_api_key && (
                <button
                  onClick={() => void handleClearKey()}
                  className="shrink-0 rounded-lg border border-slate-300 px-2.5 text-slate-500 hover:border-rose-300 hover:text-rose-600 dark:border-slate-700"
                  title="清除已保存的 API Key"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              )}
            </div>
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
              Stage 1 初筛模型（可选，留空则与主力模型一致）
            </label>
            <input
              value={draft.llm_triage_model ?? ""}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  llm_triage_model: e.target.value.trim() || null,
                })
              }
              placeholder="例如：deepseek-chat（配合 reasoner 写研报时实用）"
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
            />
          </div>
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 pt-3.5 dark:border-slate-800">
          <label className="flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300">
            <input
              type="checkbox"
              checked={draft.llm_bypass_proxy}
              onChange={(e) =>
                setDraft({ ...draft, llm_bypass_proxy: e.target.checked })
              }
              className="rounded border-slate-300 text-indigo-600"
            />
            LLM 请求直连不走代理（推荐用于 DeepSeek / 国内网关 / 本地 Ollama）
          </label>

          <button
            onClick={() => void handleTestLlm()}
            disabled={testingLlm}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
          >
            {testingLlm && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
            测试模型连通性
          </button>
        </div>

        {llmResult && (
          <div
            className={`mt-3 rounded-xl px-3.5 py-2.5 text-xs ${
              llmResult.ok
                ? "bg-emerald-50 text-emerald-800 dark:bg-emerald-950/35 dark:text-emerald-200"
                : "bg-rose-50 text-rose-800 dark:bg-rose-950/35 dark:text-rose-200"
            }`}
          >
            {llmResult.ok ? (
              <span className="flex items-center gap-1.5">
                <CheckCircle2 className="h-4 w-4 shrink-0" />
                模型 <strong>{llmResult.model}</strong> 响应正常（
                {llmResult.latency_ms}ms）：{llmResult.reply_preview}
              </span>
            ) : (
              <span className="flex items-center gap-1.5">
                <XCircle className="h-4 w-4 shrink-0" />
                连接失败：{llmResult.error}
              </span>
            )}
          </div>
        )}
      </section>

      {/* Section 2: Daily Schedule & Windows Integration */}
      <section className="rounded-2xl border border-slate-200/90 bg-white p-5 dark:border-slate-800 dark:bg-slate-900/75">
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Bell className="h-4 w-4 text-indigo-500" />
            <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
              每日推送节奏与 Windows 桌面集成
            </h3>
          </div>
          <button
            onClick={() => void handleTestToast()}
            className="rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
          >
            发送测试 Toast 通知
          </button>
        </div>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
              每日自动推送时间
            </label>
            <input
              type="time"
              value={draft.push_time}
              onChange={(e) => setDraft({ ...draft, push_time: e.target.value })}
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
            />
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
              每日精选上限（推荐 15–20 条）
            </label>
            <select
              value={draft.max_daily_items}
              onChange={(e) =>
                setDraft({ ...draft, max_daily_items: Number(e.target.value) })
              }
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
            >
              {[12, 15, 18, 20, 25].map((n) => (
                <option key={n} value={n}>
                  每日最多 {n} 条
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
              默认采集时间窗
            </label>
            <select
              value={draft.lookback_hours}
              onChange={(e) =>
                setDraft({ ...draft, lookback_hours: Number(e.target.value) })
              }
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
            >
              <option value={24}>最近 24 小时（日常推荐）</option>
              <option value={36}>最近 36 小时</option>
              <option value={48}>最近 48 小时</option>
            </select>
          </div>
        </div>

        <div className="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          {(
            [
              ["push_enabled", "启用每日后台定时自动采集与生成"],
              ["catchup_on_boot", "错过推送时间后，开机联网自动补推当日研报"],
              ["toast_enabled", "每日研报就绪后弹出 Windows 原生 Toast 通知"],
              ["autostart_enabled", "随 Windows 开机自动启动（静默驻留托盘）"],
              ["close_to_tray", "点击窗口关闭按钮时最小化至系统托盘而非退出"],
            ] as [keyof AppSettings, string][]
          ).map(([field, label]) => (
            <label
              key={field}
              className="flex cursor-pointer items-center gap-2.5 rounded-xl border border-slate-100 bg-slate-50/70 px-3 py-2.5 text-xs text-slate-700 dark:border-slate-800 dark:bg-slate-950/50 dark:text-slate-300"
            >
              <input
                type="checkbox"
                checked={Boolean(draft[field])}
                onChange={(e) =>
                  setDraft({ ...draft, [field]: e.target.checked })
                }
                className="rounded border-slate-300 text-indigo-600"
              />
              {label}
            </label>
          ))}
        </div>
      </section>

      {/* Section 3: Network Proxy */}
      <section className="rounded-2xl border border-slate-200/90 bg-white p-5 dark:border-slate-800 dark:bg-slate-900/75">
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Globe className="h-4 w-4 text-indigo-500" />
            <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
              海外信源代理与连通性诊断
            </h3>
          </div>
          <button
            onClick={() => void handleProbeNetwork()}
            disabled={probingNet}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
          >
            {probingNet ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Wifi className="h-3.5 w-3.5" />
            )}
            一键诊断连通性
          </button>
        </div>

        <div className="grid grid-cols-3 gap-2.5">
          {(
            [
              ["system", "跟随 Windows 系统代理"],
              ["manual", "手动 HTTP / SOCKS5"],
              ["direct", "直连（无代理）"],
            ] as [ProxyMode, string][]
          ).map(([mode, label]) => (
            <button
              key={mode}
              onClick={() => setDraft({ ...draft, proxy_mode: mode })}
              className={`rounded-xl border px-3 py-2 text-xs font-medium transition ${
                draft.proxy_mode === mode
                  ? "border-indigo-500 bg-indigo-50/75 text-indigo-700 dark:bg-indigo-950/50 dark:text-indigo-300"
                  : "border-slate-200 text-slate-600 dark:border-slate-700 dark:text-slate-300"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        {draft.proxy_mode === "manual" && (
          <div className="mt-3">
            <input
              value={draft.proxy_url}
              onChange={(e) => setDraft({ ...draft, proxy_url: e.target.value })}
              placeholder="例如：http://127.0.0.1:7890 或 socks5h://127.0.0.1:7891"
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
            />
          </div>
        )}

        {netReport && (
          <div className="mt-4 rounded-xl bg-slate-50 p-3.5 text-xs dark:bg-slate-950/60">
            <div className="mb-2 text-[11.5px] text-slate-500">
              当前生效代理：
              <span className="font-mono text-slate-800 dark:text-slate-200">
                {netReport.effective_proxy || "直连（未开启系统代理）"}
              </span>
              {" · "}LLM 走代理：{netReport.llm_bypass_proxy ? "否（直连）" : "是"}
            </div>
            <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
              {netReport.probes.map((p) => (
                <div
                  key={p.label}
                  className="flex items-center justify-between rounded-lg bg-white px-3 py-2 dark:bg-slate-900"
                >
                  <span className="flex items-center gap-1.5">
                    {p.ok ? (
                      <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
                    ) : (
                      <XCircle className="h-3.5 w-3.5 text-rose-500" />
                    )}
                    <span className="font-medium text-slate-700 dark:text-slate-200">
                      {p.label}
                    </span>
                  </span>
                  <span className="font-mono text-[11px] text-slate-500">
                    {p.ok ? `${p.latency_ms}ms (${p.detail})` : "失败"}
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}
      </section>

      {/* Section 4: Pipeline Logs & Data Directory */}
      <section className="rounded-2xl border border-slate-200/90 bg-white p-5 dark:border-slate-800 dark:bg-slate-900/75">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Activity className="h-4 w-4 text-indigo-500" />
            <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
              最近运行日志与本地数据
            </h3>
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={() => void api.openDataDirectory()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              打开 SQLite 数据目录
            </button>
          </div>
        </div>

        {pipelineRuns.length === 0 ? (
          <p className="py-4 text-center text-xs text-slate-400">
            尚无研报生成运行记录
          </p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead>
                <tr className="border-b border-slate-200 text-slate-500 dark:border-slate-800">
                  <th className="py-2 pr-3 font-medium">触发时间</th>
                  <th className="py-2 pr-3 font-medium">方式</th>
                  <th className="py-2 pr-3 font-medium">状态</th>
                  <th className="py-2 pr-3 font-medium">采集 → 候选 → 精选</th>
                  <th className="py-2 font-medium">Tokens</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-slate-800/80">
                {pipelineRuns.map((r) => (
                  <Fragment key={r.id}>
                    <tr>
                      <td className="py-2 pr-3 font-mono text-[11px] text-slate-600 dark:text-slate-300">
                        {r.started_at.slice(0, 19).replace("T", " ")}
                      </td>
                      <td className="py-2 pr-3 text-slate-600 dark:text-slate-300">
                        {r.trigger_type === "scheduled"
                          ? "定时推送"
                          : r.trigger_type === "catchup"
                            ? "开机补推"
                            : "手动触发"}
                      </td>
                      <td className="py-2 pr-3">
                        <span
                          className={`rounded-full px-2 py-0.5 text-[10.5px] font-semibold ${
                            r.status === "succeeded"
                              ? "bg-emerald-50 text-emerald-700 dark:bg-emerald-950/50 dark:text-emerald-300"
                              : r.status === "failed"
                                ? "bg-rose-50 text-rose-700 dark:bg-rose-950/50 dark:text-rose-300"
                                : "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300"
                          }`}
                        >
                          {r.status}
                        </span>
                      </td>
                      <td className="py-2 pr-3 font-mono text-[11px] text-slate-600 dark:text-slate-300">
                        {r.fetched_count} → {r.candidate_count} → {r.published_count}
                      </td>
                      <td className="py-2 font-mono text-[11px] text-slate-500">
                        {r.token_usage.total_tokens.toLocaleString()}
                      </td>
                    </tr>
                    {r.error_message && (
                      <tr>
                        <td
                          colSpan={5}
                          className="pb-2.5 pt-0.5 text-[11px] break-all text-rose-600 dark:text-rose-400"
                        >
                          错误详情：{r.error_message}
                        </td>
                      </tr>
                    )}
                  </Fragment>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
