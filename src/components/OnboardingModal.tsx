import {
  ArrowRight,
  CheckCircle2,
  ExternalLink,
  Globe,
  KeyRound,
  Loader2,
  Sparkles,
  Wifi,
  XCircle,
} from "lucide-react";
import { useState } from "react";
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

export function OnboardingModal() {
  const { settings } = useAppStore();
  if (!settings || settings.onboarding_completed) return null;
  return <OnboardingModalInner settings={settings} />;
}

function OnboardingModalInner({ settings }: { settings: AppSettings }) {
  const { sources, updateSettings, triggerPipeline, showNotice } = useAppStore();
  const enabledCount = sources.filter((s) => s.enabled).length;

  const [step, setStep] = useState<1 | 2>(1);
  const [draft, setDraft] = useState<AppSettings>({ ...settings });
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [probingNet, setProbingNet] = useState(false);
  const [netReport, setNetReport] = useState<ConnectivityReport | null>(null);
  const [testingLlm, setTestingLlm] = useState(false);
  const [llmResult, setLlmResult] = useState<LlmTestResult | null>(null);
  const [saving, setSaving] = useState(false);

  const currentPreset =
    LLM_PROVIDER_PRESETS.find((p) => p.id === draft.llm_provider) ??
    LLM_PROVIDER_PRESETS[0];

  const handleSelectProvider = (provider: LlmProvider) => {
    const preset = LLM_PROVIDER_PRESETS.find((p) => p.id === provider);
    if (!preset) return;
    setDraft((prev) => ({
      ...prev,
      llm_provider: provider,
      llm_base_url: preset.baseUrl || prev.llm_base_url,
      llm_model: preset.defaultModel || prev.llm_model,
      llm_bypass_proxy: preset.defaultBypassProxy,
    }));
    setLlmResult(null);
  };

  const handleProbeNetwork = async () => {
    setProbingNet(true);
    try {
      const report = await api.testNetworkConnectivity(draft);
      setNetReport(report);
    } catch (err) {
      showNotice("error", `网络探测失败: ${String(err)}`);
    } finally {
      setProbingNet(false);
    }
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

  const handleFinish = async (runNow: boolean) => {
    if (
      currentPreset.requiresKey &&
      !apiKeyInput.trim() &&
      !settings.has_api_key
    ) {
      showNotice("error", "请先填写 API Key（或切换为本地 Ollama）");
      return;
    }
    setSaving(true);
    try {
      if (apiKeyInput.trim()) {
        await api.saveApiKey(apiKeyInput.trim());
      }
      await updateSettings({ ...draft, onboarding_completed: true });
      if (runNow) {
        void triggerPipeline(48);
      }
    } catch (err) {
      showNotice("error", `保存配置失败: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const handleSkipForNow = async () => {
    await updateSettings({ ...draft, onboarding_completed: true });
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4 backdrop-blur-sm">
      <div className="w-full max-w-2xl overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-800 dark:bg-slate-900">
        {/* Header */}
        <div className="bg-gradient-to-r from-indigo-600 via-violet-600 to-sky-600 px-6 py-5 text-white">
          <div className="flex items-center gap-2.5">
            <Sparkles className="h-5 w-5" />
            <h2 className="text-lg font-semibold">欢迎使用 AI Pulse · 快速初始化</h2>
          </div>
          <p className="mt-1 text-xs text-indigo-100">
            完成网络与模型两步设置，即可每天自动采集全球 {enabledCount} 个免费 AI 一手信源并生成高质量中文研报。
          </p>
          <div className="mt-4 flex items-center gap-3 text-xs font-medium">
            <span
              className={`rounded-full px-2.5 py-0.5 ${
                step === 1 ? "bg-white text-indigo-700" : "bg-white/20 text-white"
              }`}
            >
              1. 代理与信源连通
            </span>
            <ArrowRight className="h-3.5 w-3.5 opacity-70" />
            <span
              className={`rounded-full px-2.5 py-0.5 ${
                step === 2 ? "bg-white text-indigo-700" : "bg-white/20 text-white"
              }`}
            >
              2. DeepSeek / LLM 模型配置
            </span>
          </div>
        </div>

        {/* Body */}
        <div className="p-6">
          {step === 1 ? (
            <div className="space-y-4">
              <div>
                <label className="mb-2 flex items-center gap-1.5 text-sm font-medium text-slate-800 dark:text-slate-100">
                  <Globe className="h-4 w-4 text-indigo-500" />
                  海外信源网络访问方式
                </label>
                <div className="grid grid-cols-3 gap-2.5">
                  {(
                    [
                      ["system", "跟随系统代理", "自动兼容 Clash / v2rayN"],
                      ["manual", "手动指定代理", "自定义 HTTP / SOCKS5"],
                      ["direct", "直接连接", "不使用代理"],
                    ] as [ProxyMode, string, string][]
                  ).map(([mode, title, desc]) => (
                    <button
                      key={mode}
                      onClick={() => setDraft({ ...draft, proxy_mode: mode })}
                      className={`rounded-xl border p-3 text-left transition ${
                        draft.proxy_mode === mode
                          ? "border-indigo-500 bg-indigo-50/70 dark:bg-indigo-950/40"
                          : "border-slate-200 hover:border-slate-300 dark:border-slate-700"
                      }`}
                    >
                      <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                        {title}
                      </div>
                      <div className="mt-0.5 text-[11px] text-slate-500 dark:text-slate-400">
                        {desc}
                      </div>
                    </button>
                  ))}
                </div>
              </div>

              {draft.proxy_mode === "manual" && (
                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
                    代理地址（支持 http:// 或 socks5h://）
                  </label>
                  <input
                    value={draft.proxy_url}
                    onChange={(e) =>
                      setDraft({ ...draft, proxy_url: e.target.value })
                    }
                    placeholder="http://127.0.0.1:7890"
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                  />
                </div>
              )}

              <div className="rounded-xl border border-slate-200 bg-slate-50 p-3.5 dark:border-slate-800 dark:bg-slate-950/60">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-medium text-slate-700 dark:text-slate-300">
                    连通性快速诊断（GitHub / Hugging Face / OpenAI / HN）
                  </span>
                  <button
                    onClick={() => void handleProbeNetwork()}
                    disabled={probingNet}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-slate-900 px-3 py-1.5 text-xs font-medium text-white hover:bg-slate-800 disabled:opacity-50 dark:bg-indigo-600 dark:hover:bg-indigo-500"
                  >
                    {probingNet ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Wifi className="h-3.5 w-3.5" />
                    )}
                    一键测试连通性
                  </button>
                </div>

                {netReport && (
                  <div className="mt-3 space-y-1.5 text-xs">
                    <div className="text-[11px] text-slate-500 dark:text-slate-400">
                      当前生效代理：
                      <span className="font-mono text-slate-700 dark:text-slate-200">
                        {netReport.effective_proxy || "直连（未检测到系统代理）"}
                      </span>
                    </div>
                    <div className="grid grid-cols-2 gap-1.5">
                      {netReport.probes.map((p) => (
                        <div
                          key={p.label}
                          className="flex items-center justify-between rounded-lg bg-white px-2.5 py-1.5 dark:bg-slate-900"
                        >
                          <span className="flex items-center gap-1.5 truncate">
                            {p.ok ? (
                              <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-500" />
                            ) : (
                              <XCircle className="h-3.5 w-3.5 shrink-0 text-rose-500" />
                            )}
                            <span className="truncate">{p.label}</span>
                          </span>
                          <span className="font-mono text-[11px] text-slate-500">
                            {p.ok ? `${p.latency_ms}ms` : "不通"}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </div>

              <div className="flex items-center justify-between pt-2">
                <button
                  onClick={() => void handleSkipForNow()}
                  className="text-xs text-slate-500 hover:text-slate-700 dark:text-slate-400"
                >
                  稍后在设置中配置
                </button>
                <button
                  onClick={() => setStep(2)}
                  className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-700"
                >
                  下一步：配置模型
                  <ArrowRight className="h-4 w-4" />
                </button>
              </div>
            </div>
          ) : (
            <div className="space-y-4">
              <div>
                <label className="mb-2 flex items-center gap-1.5 text-sm font-medium text-slate-800 dark:text-slate-100">
                  <KeyRound className="h-4 w-4 text-indigo-500" />
                  选择研报生成模型服务商
                </label>
                <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                  {LLM_PROVIDER_PRESETS.slice(0, 8).map((preset) => (
                    <button
                      key={preset.id}
                      onClick={() => handleSelectProvider(preset.id)}
                      className={`rounded-xl border px-2.5 py-2 text-left text-xs transition ${
                        draft.llm_provider === preset.id
                          ? "border-indigo-500 bg-indigo-50/70 font-semibold text-indigo-700 dark:bg-indigo-950/50 dark:text-indigo-300"
                          : "border-slate-200 text-slate-700 hover:border-slate-300 dark:border-slate-700 dark:text-slate-300"
                      }`}
                    >
                      <div className="truncate">{preset.label}</div>
                      {preset.badge && (
                        <span className="mt-0.5 inline-block text-[10px] font-medium text-indigo-500">
                          {preset.badge}
                        </span>
                      )}
                    </button>
                  ))}
                </div>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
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
                    模型名称
                  </label>
                  <input
                    value={draft.llm_model}
                    onChange={(e) =>
                      setDraft({ ...draft, llm_model: e.target.value })
                    }
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                  />
                  {draft.llm_provider === "deepseek" && (
                    <p className="mt-1 text-[10.5px] text-amber-600 dark:text-amber-400">
                      DeepSeek API 模型名请填 <code className="font-mono">deepseek-flash</code> 或 <code className="font-mono">deepseek-v4-pro</code>
                    </p>
                  )}
                </div>
              </div>

              {currentPreset.requiresKey && (
                <div>
                  <div className="mb-1 flex items-center justify-between">
                    <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                      API Key（加密存入 Windows 凭据管理器）
                    </label>
                    {currentPreset.keyHintUrl && (
                      <button
                        onClick={() =>
                          void api.openExternalUrl(currentPreset.keyHintUrl)
                        }
                        className="inline-flex items-center gap-1 text-[11px] text-indigo-600 hover:underline dark:text-indigo-400"
                      >
                        获取 API Key
                        <ExternalLink className="h-3 w-3" />
                      </button>
                    )}
                  </div>
                  <input
                    type="password"
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                    placeholder={
                      settings.has_api_key
                        ? `已保存 (${settings.api_key_hint})，留空保持不变`
                        : "sk-..."
                    }
                    className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 font-mono text-xs outline-none focus:border-indigo-500 dark:border-slate-700 dark:bg-slate-950"
                  />
                </div>
              )}

              <label className="flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300">
                <input
                  type="checkbox"
                  checked={draft.llm_bypass_proxy}
                  onChange={(e) =>
                    setDraft({ ...draft, llm_bypass_proxy: e.target.checked })
                  }
                  className="rounded border-slate-300 text-indigo-600"
                />
                LLM 请求直连（不走代理，推荐用于 DeepSeek / 硅基流动 / 本地 Ollama）
              </label>

              {/* Test LLM */}
              <div className="flex items-center justify-between rounded-xl border border-slate-200 bg-slate-50 px-3.5 py-2.5 dark:border-slate-800 dark:bg-slate-950/60">
                <div className="min-w-0 flex-1 text-xs">
                  {llmResult ? (
                    llmResult.ok ? (
                      <span className="flex items-center gap-1.5 text-emerald-600 dark:text-emerald-400">
                        <CheckCircle2 className="h-4 w-4 shrink-0" />
                        连接成功（{llmResult.latency_ms}ms）：{llmResult.reply_preview}
                      </span>
                    ) : (
                      <span className="flex items-center gap-1.5 text-rose-600 dark:text-rose-400">
                        <XCircle className="h-4 w-4 shrink-0" />
                        <span className="truncate">{llmResult.error}</span>
                      </span>
                    )
                  ) : (
                    <span className="text-slate-500">建议先测试一次模型接口连通性</span>
                  )}
                </div>
                <button
                  onClick={() => void handleTestLlm()}
                  disabled={testingLlm}
                  className="ml-3 shrink-0 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200"
                >
                  {testingLlm ? "测试中..." : "测试模型连接"}
                </button>
              </div>

              <div className="flex items-center justify-between pt-2">
                <button
                  onClick={() => setStep(1)}
                  className="rounded-lg px-3 py-2 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                >
                  上一步
                </button>
                <div className="flex items-center gap-2">
                  <button
                    onClick={() => void handleFinish(false)}
                    disabled={saving}
                    className="rounded-xl border border-slate-300 px-3.5 py-2 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
                  >
                    仅保存配置
                  </button>
                  <button
                    onClick={() => void handleFinish(true)}
                    disabled={saving}
                    className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-700 disabled:opacity-50"
                  >
                    {saving && <Loader2 className="h-4 w-4 animate-spin" />}
                    保存并立即生成今日研报
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
