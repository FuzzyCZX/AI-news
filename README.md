# AI Pulse · Windows 每日 AI 前沿情报桌面应用

轻量、低打扰、高信噪比的 Windows 原生每日 AI 技术情报阅读器，基于 **Tauri v2（Rust + React/TypeScript）+ SQLite FTS5 + 两阶段 LLM 研报引擎** 构建。

## 核心特性

- **四大聚焦维度**：
  1. **前沿模型发布 / 测评分刷新**：OpenAI、Google DeepMind、Google AI、Hugging Face、Qwen、DeepSeek、Mistral、Simon Willison、LMArena、SWE-bench 等。
  2. **前沿模型最新能力**：Hugging Face Daily Papers、Ahead of AI、Lil'Log、Latent Space、NVIDIA AI Blog 等。
  3. **热门社区开源方案**：GitHub Trending (AI 精选)、Hugging Face Trending Models、Hacker News AI 热议、Reddit `r/LocalLLaMA`、vLLM / llama.cpp / SGLang / Ollama / Transformers / LangGraph 发版动态。
  4. **各端技术标准更新**：MCP、A2A、OpenAI/Anthropic SDK、Chrome WebGPU / Built-in AI、ONNX Runtime、Apple MLX、Google LiteRT、Transformers.js、Safetensors、Windows Developer Blog。
- **100% 免费公开信源**：所有预设信源均采用免费官方 RSS/Atom、GitHub `releases.atom`（零 API 限额）与公开 JSON API，支持自定义新增 RSS 或 GitHub 仓库监控。
- **两阶段 LLM 智能研报（默认适配 DeepSeek）**：
  - Stage 0：时间窗过滤 + 跨日 URL 去重 + 弱摘要正文补全（零 Token）。
  - Stage 1：LLM 降噪、跨源同事件聚类合并、四大维度归类与 S/A/B 分级打分。
  - Stage 2：生成中文精准标题、三段式结构化研报（核心事实 / 技术突破 / 参考价值）、关键数据指标胶囊与每日 30 秒全局总览。
  - 同时兼容 DeepSeek（默认）、OpenAI、Gemini、Anthropic Claude、硅基流动、OpenRouter、本地 Ollama 及自定义 OpenAI 兼容网关；API Key 加密保存在 Windows 凭据管理器中。
- **Windows 原生体验**：
  - 系统托盘常驻、关闭最小化至托盘、单实例防多开。
  - 每日定时推送（默认 `09:00`）+ 错过开机自动补推 + Windows 原生 Toast 通知。
  - 自动读取 Windows 系统代理（兼容 Clash / v2rayN），并支持 LLM 请求单独直连（方便 DeepSeek 与本地 Ollama）。
  - SQLite + FTS5 中英文历史全文检索、星标收藏、一键复制/导出 Markdown 研报。

## 开发与构建

### 前置依赖（Windows）
- Node.js >= 20
- Rust >= 1.87（MSVC 工具链）与 Visual Studio Build Tools
- Microsoft Edge WebView2 Runtime（Windows 10/11 默认自带）

### 本地开发运行
```powershell
npm install
npm run tauri dev
```

### 运行单元测试与类型检查
```powershell
npm run typecheck
cargo test --manifest-path src-tauri/Cargo.toml
```

### 构建 Windows 生产安装包（NSIS）
```powershell
npm run tauri build
```
构建产物位于 `src-tauri/target/release/ai-pulse.exe` 与 `src-tauri/target/release/bundle/nsis/`。
