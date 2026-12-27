<p align="center">
  <img src="docs/images/hero-banner.jpg" alt="F1 25 AI 工程师遥测插件横幅" width="100%" />
</p>

<h1 align="center">F1 25 AI 工程师遥测插件</h1>

<p align="center">
  <a href="README.md">English</a> &nbsp;|&nbsp; <b>简体中文</b>
</p>

<p align="center">
  <a href="https://github.com/TAsteroid/F1-25-telemetry-record/releases/latest">
    <img src="https://img.shields.io/github/v/release/TAsteroid/F1-25-telemetry-record?style=flat-square&color=FF8000&label=Release" alt="最新版本" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/TAsteroid/F1-25-telemetry-record?style=flat-square&color=2b3137" alt="MIT 开源协议" />
  </a>
  <img src="https://img.shields.io/badge/F1%2025-2025%20%26%202026%20Pack-e10600?style=flat-square" alt="支持 F1 25 与 2026 Season Pack" />
  <img src="https://img.shields.io/badge/Swofty%20Launcher-%3E%3D1.10.86-FF8000?style=flat-square" alt="Swofty Launcher" />
  <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20C%2B%2B23-dea584?style=flat-square" alt="Rust + C++23" />
  <img src="https://img.shields.io/badge/MCP-Streamable%20HTTP%20%2B%20Stdio-00b894?style=flat-square" alt="内置 MCP Server" />
</p>

<p align="center">
  一个由 <b>Swofty Launcher</b> 原生托管的 <b>F1 25</b>（兼容 2025 原版与 2026 Season Pack）遥测导出与 <b>AI 赛道工程师</b> 开源模组。<br/>
  将 60Hz UDP 遥测流清洗导出为 AI 易读的结构化数据，内置零依赖 <b>MCP Server + 多 CLI / API 工程师</b>，并在游戏内直接打通双向语音电台（TR）与实时 MFD / 进站策略执行。
</p>

> [!IMPORTANT]
> **仅限单人离线模式**：本模组附带原生 C++ 引擎插件（`native/ai_engineer_radio.dll`）用于游戏内电台与实时 MFD 控制，请仅在 Swofty Launcher 的**单人离线 Profile** 中启用，联机前切回原版 Profile 即可。不修改 `F1_25.exe`、不影响存档、不随游戏小更新失效。

---

## 视觉亮点一览

<p align="center">
  <img src="docs/images/showcase-radio-zh.jpg" alt="v0.5.2 电台防撞车与一键静音原版工程师" width="48%" />
  &nbsp;
  <img src="docs/images/showcase-mfd-zh.jpg" alt="v0.5.1 自动 MFD 与车库手动调校清晰分组" width="48%" />
</p>

---

## 系统架构与数据流

```mermaid
flowchart LR
  subgraph Game["F1 25 / 2026 Season Pack"]
    UDP["60Hz UDP 遥测流<br/>(端口 20777)"]
    DLL["原生 C++ 插件<br/>(ai_engineer_radio.dll)<br/>通话键接管 · MFD · 电台防撞车 · 静音"]
  end

  subgraph Addon["Swofty Addon (Rust 后台服务)"]
    PIPE["遥测清洗与导出<br/>summary.json & hotlap.csv<br/>正赛自动策略触发器"]
    HUB["电台中心与指令桥接<br/>自动 MFD / 车库手动边界防护"]
    MCP["内置 MCP Server<br/>(HTTP :20779 + --mcp Stdio)"]
    VOICE["语音引擎<br/>WinMM 录音 · STT / 原生多模态<br/>SAPI / OneCore / 云端 TTS"]
  end

  subgraph AI["AI 赛道工程师后端"]
    CLI["多 CLI Agent<br/>Antigravity · Claude Code<br/>Codex · Gemini CLI"]
    API["DeepSeek / OpenAI 兼容 API<br/>(文本 + 原生音频直传)"]
  end

  UDP --> PIPE
  DLL <--> HUB
  PIPE --> HUB
  HUB <--> VOICE
  HUB <--> MCP
  MCP <--> CLI
  HUB <--> CLI
  HUB <--> API
```

---

## 核心特性

### 1. 游戏内语音电台（TR）与防撞车队列（`v0.5.2`）
- **接管原版电台通话键（`swofty::voice`）**：按方向盘/手柄原生 Talk 键即可直接开口用中/英文向 AI 提问（原版语音指令如 `Box this lap` 依然正常生效）。
- **AI 电台防撞车排队 + 被抢占自动重播（默认生效）**：
  - 原生 DLL 订阅 `speech.line` / `speech.line.timed` / `speech.line.end`，按真实语音时长追踪原版工程师播报，等待原版说完并冷却 **450ms** 后再投递 AI 语音，不再叠音吵架。
  - 实时监听 `radio.line.end`，若播报中途被游戏突发语音抢麦打断（`preempted` / `expired` / `dropped`），自动保留音频并在频道空闲后**自动重播（最多 2 次）**，关键策略绝不漏听。
- **可选一键静音原版工程师电台**：
  - 在 **AI Engineer → Settings** 或 Swofty 原生插件选项中打开 **`Mute Stock Race Engineer Radio (F1 25)`**（默认关闭），基于 `speech::mute("engineer", CATEGORY_RADIO)` 静音原版工程师 TR，**游戏内约 4 秒热生效无需重启**，卸载插件时自动恢复原版声音。
- **无麦快捷呼叫**：内置游戏内 `AI ENGINEER` MFD 快捷页，按右键即可触发 `AI SETUP DIAG` / `AI PIT & WEATHER` / `AI PACE & ERS`。
- **稳定录音与本地离线音色**：独立 WinMM `waveIn*` 常驻线程录音 + **`Test Mic & STT (3s)`** 一键测麦诊断；支持自动探测 Windows **SAPI / OneCore** 本地音色（如 `Kangkang`、`Huihui`、`Yaoyao` 等）及可调语速 `tts_rate`，并可自定义工程师人设风格（干练 `terse` / 技术 `technical` / 亲和 `friendly` / 自定义 `custom`）。

### 2. 多 CLI Agent 接入、一键 MCP 与原生多模态音频直传（`v0.5.0`）
| 接入模式 | 支持后端 | 核心能力 |
| :--- | :--- | :--- |
| **CLI Agent** | **Antigravity (`agy`)**、**Claude Code (`claude`)**、**OpenAI Codex (`codex`)**、**Gemini CLI (`gemini`)** | 自动探测路径与模型下拉选择、**一键 Auto-Register MCP & Permissions**（安全合并最小权限不覆盖原配置）、静默无黑框后台常驻、跨轮次赛中续接与赛后接管复盘。 |
| **API 模式** | **DeepSeek / OpenAI 兼容 API**（Gemini / GPT-4o / Qwen 等） | **Verify API & Fetch Models** 一键鉴权并拉取模型列表；支持 **原生多模态音频直传**（静音过滤后直传 `16kHz` WAV，跳过 STT 延迟更低，自动回填识别文本）。 |
| **MCP Only** | 任意外部 MCP 客户端 | 提供 **9 个 MCP Tools**、**4 个 Resources** 与 `GET /api/v1/events` SSE 实时事件流，支持 Streamable HTTP（`127.0.0.1:20779/mcp`）与 `--mcp` Stdio 双模式。 |
| **Both** | CLI / API + 外部 MCP | 同时启用游戏内语音自动回复与外部 MCP 深度分析。 |

### 3. 自动 MFD 与车库手动调校清晰分界（`v0.5.1`）
升级系统提示词、MCP 返回字段与 `AI Commands` 面板，彻底杜绝 AI 误称车库滑块已自动写入游戏：

| `AI Commands` 分组 | 执行方式 | 覆盖项目 |
| :--- | :--- | :--- |
| **LIVE MFD / PIT STOP** | 游戏主线程 / 进站队列自动执行生效 | 刹车平衡、开油/收油差速器、燃油模式、下一次进站轮胎配方（全雨/半雨/软/中/硬）、进站前翼微调（`up`/`down`/`balance`）、下一次进站胎压、`Box` 本圈进站、策略弹窗确认/保持 |
| **GARAGE SETUP** | 需玩家在 F1 25 车库调校界面手动修改（在 `Mark as Applied` 上方明确提醒） | 前后翼角度、悬挂、防倾杆、车身高度、倾角/前束、刹车压力、发动机制动、配重、初始油量 |
| **DRIVER WHEEL / ADVISORY** | 车手方向盘操作与策略建议 | ERS 部署模式建议与赛道驾驶建议 |

- **非正赛自动过滤无效前翼指令**：练习赛 / 排位赛 / 计时赛自动屏蔽仅正赛进站可用的 `wing:*` 语音指令，消除 `voice:'wing:up' -> not active` 报错噪音。
- **去重与告警高亮**：自动合并重复的实时 MFD diff，并在执行日志出现失败或未激活项时自动切换告警高亮。

### 4. 自动正赛策略播报（`v0.4.0+`）
- 仅在正赛 / 冲刺赛激活，自动跳过暖胎圈、暂停、观战及完赛/退赛状态。
- **五大智能触发器**：
  1. **每 N 圈定期播报**（默认 10 圈，应急提醒后 30 秒静默防抖）；
  2. **安全车 / 虚拟安全车**（双通道去重 + VSC 升级 Full SC 识别）；
  3. **红旗**（提示免费换胎与修补前翼）；
  4. **新增车损 / 动力单元故障 / 爆缸卡死**（**5 秒后缘滑动防抖**，合并连续碰撞损伤后现算最新遥测单次播报；爆缸/卡死立即播报，闪回或修好自动取消）；
  5. **最后 N 圈冲刺 / 防守**（单次触发）。
- **安全默认项**：默认仅口播建议（`auto_strategy_allow_mfd_actions = false`），避免自动误触发进站或改车。

### 5. 双协议 60Hz 遥测清洗与导出（`summary.json` & `hotlap.csv`）
- **双协议无缝兼容**：自动解析 **F1 25（`2025` 格式，22 车）** 与 **2026 Season Pack（`2026` 格式，24 车、量化 `int16` G 值）**，支持 Swofty 自定义赛道名。
- **四类核心遥测全覆盖**：
  - **环境与天气预报**：赛道/空气温度、实时天气、多时段未来 `weather_forecast`（降雨概率 `rain_percentage`、温变与准确度）、SC/VSC/红旗统计、预测进站窗口与完整 `PacketCarSetupData`。
  - **轮胎与底盘**：第 1 圈即可读取的顶层 `live_tyres` 快照、动态热胎压 `pressure_psi`、四轮表温/胎芯温/磨损/刹车温、滑移率与悬架/空力车高（`rl/rr/fl/fr`），以及可用备胎集 `tyre_sets`（`PacketTyreSetsData`，ID 12）。
  - **车损与动力单元耐久**：完整 46B `PacketCarDamageData`（六处空力面、四轮损伤/起泡/刹车损伤、DRS/ERS 故障、变速箱与发动机、六大动力单元部件 `MGU-H`/`ES`/`CE`/`ICE`/`MGU-K`/`TC`）。
  - **燃油、ERS 与低开销车距**：单圈耗油量 `fuel_used_kg`、ERS 释放/回收/净能耗与模式占比，以及平时每圈算一次、呼叫电台或 MCP 查询时立即现算的 **前后两位（P-2..P+2）与队友时间差**。
  - **灵活降采样与闪回裁剪**：默认 `5 Hz`（约 400–450 行/圈，支持闪回自动裁剪），可在 Settings 切换 `10 Hz` / `Every 12 m` / `Every 15 m`。

---

## 快速上手（Windows + Swofty Launcher）

1. **安装 Addon**
   - 前往 [Latest Release](https://github.com/TAsteroid/F1-25-telemetry-record/releases/latest) 下载最新 `tasteroid.ai-engineer-telemetry.swoftyaddon`。
   - 打开 **Swofty Launcher → Addons** 安装该文件，并在**单人离线 Profile** 中开启。
   - 在左侧边栏打开 **AI Engineer**，确认状态胶囊显示 `LISTENING :20777` 与 `MCP :20779`。

2. **在 F1 25 开启 UDP 遥测与语音识别**
   - 进入 F1 25 → `Settings → Telemetry Settings`：
     - `UDP Telemetry`：**On** ｜ `UDP Broadcast Mode`：**Off**
     - `UDP IP Address`：`127.0.0.1` ｜ `UDP Port`：`20777`
     - `UDP Send Rate`：`60Hz` ｜ `UDP Format`：`2025`（或 `2026`）
   - 开启游戏内 **语音识别（Speech Recognition）**，即可启用方向盘电台通话键接管。

3. **配置 AI 接入模式、语音后端与静音开关**
   - 打开 **AI Engineer → Settings**：
     - 点击 **Choose Folder…** 设置遥测导出目录，并选择模式（**CLI Agent** / **DeepSeek & OpenAI API** / **MCP Only** / **Both**）。
     - **CLI 模式**：点击 **Detect CLI & Fetch Models** 探测路径与模型，再点击 **Auto-Register MCP & Permissions** 一键注册 MCP。
     - **API 模式**：填入 Base URL 与 API Key，点击 **Verify API & Fetch Models** 选择模型，也可开启 **Native Multimodal Audio Passthrough** 原生音频直传。
     - **语音与电台**：按需选择 STT（Windows 原生 / 本地 `whisper-cli.exe` / 云端 STT / 多模态）与本地 TTS 音色；如需专属 AI 电台，打开 **`Mute Stock Race Engineer Radio (F1 25)`** 即可。

4. **免开游戏一键测试**
   - 进入 **Radio & AI** 标签页，直接点击 **`Test Mic & STT (3s)`** 或发送测试文本消息，无需启动 F1 25 即可验证语音识别与 AI 回复链路。

---

## MCP Server 与协议文档

模组内置零依赖 MCP Server，提供 **9 个 MCP Tools**（`get_telemetry_summary`、`get_hotlap_csv`、`list_recorded_laps`、`select_hotlap`、`propose_setup_change`、`execute_mfd_command`、`get_command_status`、`get_radio_requests`、`reply_to_radio`）、**4 个 Resources** 与 SSE 事件流（`GET /api/v1/events`）。

- **Streamable HTTP**：`http://127.0.0.1:20779/mcp`
- **Stdio 模式**：`f1-ai-engineer-helper --mcp`（导出目录内会自动生成 `mcp_config.example.json` 配置样例）
- **AI 桥接与 MCP 协议文档**：[`docs/ai-bridge-protocol.md`](docs/ai-bridge-protocol.md)
- **自定义 CLI Agent 适配指南**（可直接交给 AI 助手按规范自动新增其他 CLI 支持）：[`docs/cli-adapter-guide.md`](docs/cli-adapter-guide.md)

---

## 自行编译与打包

```bash
# 运行全部单元测试与端到端集成测试
cargo test

# 交叉编译 Windows (.exe + 原生 DLL) 与 Linux 二进制并生成 .swoftyaddon 安装包
./scripts/package.sh
```

打包产物位于 `dist/tasteroid.ai-engineer-telemetry.swoftyaddon`。

---

## 近期版本更新记录

| 版本 | 核心更新 |
| :--- | :--- |
| **[v0.5.2](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.2)** | AI 电台防撞车排队（450ms 冷却 + 被抢占自动重播最多 2 次）与可选一键静音原版工程师（约 4 秒热生效）。 |
| **[v0.5.1](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.1)** | 明确自动 MFD 与车库手动调校边界、非正赛过滤 `wing:*` 报错、AI Commands 去重三组展示与异常高亮。 |
| **[v0.5.0](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.0)** | 支持 4 家 CLI Agent（Antigravity / Claude Code / Codex / Gemini CLI）、一键注册 MCP 与权限、API 原生多模态音频直传。 |
| **[v0.4.5](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.4.5)** | WinMM `waveIn*` 独立录音线程重写、`Test Mic & STT (3s)` 一键测麦与诊断、Whisper 无黑框静默启动。 |
| **[v0.4.0 – v0.4.3](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.4.3)** | 按模式条件渲染 Settings UI、模型下拉选择、Windows SAPI/OneCore 本地音色、车损 5 秒防抖、工程师风格自定义、`live_tyres` 与备胎集、自动正赛策略播报。 |

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
