<p align="center">
  <img src="docs/images/hero-banner.jpg" alt="F1 25 AI Engineer Telemetry Hero Banner" width="100%" />
</p>

<h1 align="center">F1 25 AI Engineer Telemetry</h1>

<p align="center">
  <b>English</b> &nbsp;|&nbsp; <a href="README_ZH.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/TAsteroid/F1-25-telemetry-record/releases/latest">
    <img src="https://img.shields.io/github/v/release/TAsteroid/F1-25-telemetry-record?style=flat-square&color=FF8000&label=Release" alt="Latest Release" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/TAsteroid/F1-25-telemetry-record?style=flat-square&color=2b3137" alt="MIT License" />
  </a>
  <img src="https://img.shields.io/badge/F1%2025-2025%20%26%202026%20Pack-e10600?style=flat-square" alt="F1 25 & 2026 Season Pack" />
  <img src="https://img.shields.io/badge/Swofty%20Launcher-%3E%3D1.10.86-FF8000?style=flat-square" alt="Swofty Launcher" />
  <img src="https://img.shields.io/badge/UI-Auto%20EN%20%2F%20ZH-3b82f6?style=flat-square" alt="Auto Bilingual UI" />
  <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20C%2B%2B23-dea584?style=flat-square" alt="Rust + C++23" />
  <img src="https://img.shields.io/badge/MCP-10%20Tools%20%2B%205%20Resources-00b894?style=flat-square" alt="MCP Server" />
</p>

<p align="center">
  A native <b>Swofty Launcher</b> addon that turns F1 25's 60Hz UDP telemetry into structured AI-ready data, pairs it with a built-in <b>MCP Server, Multi-CLI / API Race Engineer, Persona Cards & Local Race Memory</b>, and delivers 24 kHz voice team radio plus live MFD & pit-stop execution directly inside the game.
</p>

> [!IMPORTANT]
> **Single-Player Offline Only**: This addon bundles a native C++ game plugin (`native/ai_engineer_radio.dll`) for in-game team radio and live MFD execution. Enable it only in a **single-player offline Profile** in Swofty Launcher, and switch back to your stock Profile before playing online. It never patches `F1_25.exe` and never modifies save files.

---

## Visual Overview (`v0.6.0`)

<p align="center">
  <img src="docs/images/feature-showcase-en.jpg" alt="F1 25 AI Engineer Telemetry v0.6.0 Feature Showcase" width="100%" />
</p>

---

## Architecture & Data Flow

```mermaid
flowchart LR
  subgraph Game["F1 25 / 2026 Season Pack"]
    UDP["60Hz UDP Telemetry<br/>(Port 20777)"]
    DLL["Native C++ Plugin<br/>(ai_engineer_radio.dll)<br/>Talk Key · MFD · Radio Queue · Gain · Mute"]
  end

  subgraph Addon["Swofty Addon (Rust Helper · Auto EN/ZH UI)"]
    PIPE["Telemetry Pipeline<br/>summary.json & hotlap.csv<br/>6 Auto-Strategy Triggers"]
    MEM["Persona Cards & Race Memory<br/>(.md Personas · Local Markdown · BM25)"]
    HUB["Radio Hub & Command Bridge<br/>Live MFD vs. Garage Guardrails"]
    MCP["Built-in MCP Server<br/>(HTTP :20779 + --mcp Stdio)<br/>10 Tools · 5 Resources"]
    VOICE["Voice Engine<br/>WinMM Mic · STT / Multimodal<br/>24 kHz SAPI / OneCore / Cloud TTS"]
  end

  subgraph AI["AI Race Engineer Backends"]
    CLI["CLI Agents<br/>Antigravity · Claude Code<br/>Codex · Gemini CLI"]
    API["OpenAI / DeepSeek API<br/>(Text · Native Audio · Tool Calling)"]
  end

  UDP --> PIPE
  DLL <--> HUB
  PIPE --> HUB
  PIPE --> MEM
  MEM <--> HUB
  MEM <--> MCP
  HUB <--> VOICE
  HUB <--> MCP
  MCP <--> CLI
  HUB <--> CLI
  HUB <--> API
```

---

## Core Features

### 1. Engineer Persona Cards & Per-Persona Local Race Memory (`v0.6.0`)
- **Engineer Persona Card Manager (`.md`, up to 8,000 chars)**:
  - Opt-in `persona_cards_enabled` switch (off by default to preserve the classic reply style + single-box prompt workflow, whose custom prompt limit has also been expanded from 600 to **8,000 characters**).
  - Import, switch, hot-reload, edit in your external editor, open dedicated memory folders, and safely delete cards to the Windows Recycle Bin (`SHFileOperationW`). Warm CLI sessions automatically hash-deduplicate persona updates to avoid redundant token usage.
- **Isolated Local Markdown Race Memory (Pure Rust, Zero Extra Dependencies)**:
  - Each persona maintains its own isolated human-editable Markdown folder (`driver_profile.md`, `tracks/<track>.md`, `weekends/<date>_<track>.md`) — open and edit directly in Notepad, VS Code, or Obsidian.
  - **Zero-LLM Session Summaries**: Automatically writes a compact 10–15 line session summary on session end (`SEND`) or transition, and logs key radio exchanges & MFD actions without spending extra tokens.
  - **On-Demand Bilingual BM25 Recall**: Exposed via the 10th MCP tool **`race_memory`** (plus `f1://memory/index` resource) and OpenAI Function Calling in API mode (up to 2 tool rounds, with automatic silent fallback for gateways that do not support `tools`).

### 2. Auto-Follow Bilingual UI (`v0.6.0`)
- Automatically follows **Swofty Launcher's language setting**: switches all 5 tabs (`Live`, `Laps & Hotlap`, `Radio & AI`, `AI Commands`, `Settings`), status banners, toast notifications, and sidebar summaries between **Simplified Chinese** and **English** in real time without restarting the launcher.

### 3. 24 kHz Voice Team Radio, Gain Control & Anti-Collision Queue (`v0.5.2` / `v0.5.4` / `v0.6.0`)
- **24 kHz Local SAPI TTS (`v0.6.0`)**: Upgraded Windows SAPI synthesis from 16 kHz to **`24 kHz` 16-bit mono PCM**, aligning natively with `NaturalVoiceSAPIAdapter` (Edge / Azure natural voices) with zero resampling loss.
- **Independent Radio Volume / Gain (`v0.5.4`)**: Adjust **Radio Voice Volume (Gain)** from **`20%` to `400%`** in Settings (live on the very next AI line, no restart required). Passes native soft-clipping gain (`rd::Message::gain`) on Swofty Core v2 and uses `tanh` PCM soft-clipping fallback on Core v1.
- **Anti-Collision Radio Queue + Preempted Retry (`v0.5.2`)**: Tracks stock engineer audio duration (`speech.line` / `speech.line.timed` / `speech.line.end`), waits for stock chatter plus a **450ms cooldown**, and automatically **retries up to 2x** if an urgent game call preempts/drops AI audio mid-sentence.
- **Optional 1-Click Stock Engineer Mute (`v0.5.2`)**: Toggle **Mute Stock Race Engineer Radio (F1 25)** in Settings or Swofty native options (`speech::mute`, hot-syncs in ~4s without restart, auto-restores on unload).
- **Native Talk-Key & MFD Quick-Ask**: Hold F1 25's native Talk key to speak in Chinese or English (stock voice commands stay active), or trigger `AI SETUP DIAG` / `AI PIT & WEATHER` / `AI PACE & ERS` from the in-game `AI ENGINEER` MFD page. Includes a dedicated WinMM `waveIn*` mic thread and 1-click **Test Mic & STT (3s)** diagnostic.

### 4. Multi-CLI Agents, API Backends & Native Multimodal Audio (`v0.5.0`)
| Mode | Supported Backends | Key Capabilities |
| :--- | :--- | :--- |
| **CLI Agent** | **Antigravity (`agy`)**, **Claude Code (`claude`)**, **OpenAI Codex (`codex`)**, **Gemini CLI (`gemini`)** | Auto-detect binary & fetch models, **1-click Auto-Register MCP & Permissions** (non-destructive merge), silent background runs with live session resume (`--resume` / `codex exec resume`), and post-race handoff command. |
| **API Mode** | **DeepSeek / OpenAI-Compatible APIs** (Gemini, GPT-4o, Qwen, etc.) | **Verify API & Fetch Models** dropdown; supports **Native Multimodal Audio Passthrough** (sends silence-filtered `16kHz` WAV via `input_audio` to skip STT latency) and automatic `race_memory` function calling. |
| **MCP Only** | Any MCP Client (IDE, Desktop, Custom) | Exposes **10 MCP Tools**, **5 Resources**, and SSE event stream (`GET /api/v1/events`) over Streamable HTTP (`127.0.0.1:20779/mcp`) or `--mcp` Stdio. |
| **Both** | CLI / API + External MCP | Run automated voice radio alongside external MCP tooling simultaneously. |

### 5. Live MFD / Pit-Stop Execution vs. Manual Garage Setup (`v0.5.1`)
AI commands are strictly separated so the engineer never falsely claims it edited garage-only car setup sliders in-game:

| Category in `AI Commands` | Execution Behavior | Examples |
| :--- | :--- | :--- |
| **LIVE MFD / PIT STOP** | Auto-executed in-game on the main thread / pit queue | Brake bias, on/off-throttle differential, fuel mix, next pit tyre compound (`Wet`/`Inter`/`Soft`/`Medium`/`Hard`), pit front wing (`up`/`down`/`balance`), next pit tyre pressures, `Box this lap`, strategy confirm/keep |
| **GARAGE SETUP** | Manual adjustment in F1 25 Car Setup screen (explicit reminder above `Mark as Applied`) | Front/rear wings, suspension, ARBs, ride height, camber/toe, brake pressure, engine braking, ballast, fuel load |
| **DRIVER WHEEL / ADVISORY** | Driver recommendation only | ERS deployment mode and tactical driving advice |

- **Non-Race Filtering**: Automatically filters race-only `wing:*` pit commands in Practice, Qualifying, and Time Trial to eliminate `voice:'wing:up' -> not active` noise, merges duplicate MFD diffs, and highlights failed/inactive execution logs.

### 6. Auto Race-Strategy Briefings — 6 Smart Triggers (`v0.4.0` – `v0.5.3`)
Active only during Races / Sprints (automatically skips formation lap, pause, spectator, and finished/DNF states; defaults to voice-only advice with `auto_strategy_allow_mfd_actions = false`):
1. **Weather Change & Rain Forecast Lead Alert (`v0.5.3`)**: 3-tier weather state machine (`Dry` / `LightRain` / `HeavyRain`) triggers on real tyre-crossover shifts (ignoring cloud-only flips) and scans forecasts up to `auto_strategy_weather_lead_min` ahead (default `10 min`, configurable `0..=30`) to warn before rain starts or stops.
2. **Safety Car / VSC**: Dual-channel deduplication + VSC → Full SC escalation.
3. **Red Flag**: Free tyre change & front-wing repair reminder.
4. **Car Damage / PU Fault / Blowout**: **5-second trailing debounce** coalesces multi-part crashes into one fresh briefing; immediate alert on engine blowout/seizure; cancelled on flashback/repair.
5. **Periodic Interval**: Default every 10 laps (30s quiet window after urgent alerts).
6. **Final N Laps Push / Defend**: Single closing-stint briefing.

### 7. Dual-Protocol 60Hz Telemetry Pipeline (`summary.json` & `hotlap.csv`)
- **Full Compatibility**: Seamlessly parses **F1 25 (`2025` format, 22 cars)**, **2026 Season Pack (`2026` format, 24 cars, quantized `int16` G-forces)**, and Swofty custom track names.
- **Complete Coverage**: Weather forecast, live top-level `live_tyres` & dynamic hot `pressure_psi`, `tyre_sets` (`PacketTyreSetsData`), complete 46B `PacketCarDamageData` & all 6 PU components (`MGU-H`/`ES`/`CE`/`ICE`/`MGU-K`/`TC`), per-lap `fuel_used_kg` & ERS balance, on-demand **P-2..P+2 rival & teammate deltas**, flashback trimming, and configurable sampling (`5 Hz` default / `10 Hz` / `Every 12 m` / `Every 15 m`).

---

## Quick Start (Windows + Swofty Launcher)

1. **Install the Addon**
   - Download `tasteroid.ai-engineer-telemetry.swoftyaddon` from the [Latest Release](https://github.com/TAsteroid/F1-25-telemetry-record/releases/latest).
   - Open **Swofty Launcher → Addons**, install the file, and enable it in a **single-player offline Profile**.
   - Open **AI Engineer** in the left sidebar (the UI automatically matches Swofty Launcher's language) and confirm `LISTENING :20777` and `MCP :20779`.

2. **Enable F1 25 UDP Telemetry & Speech Recognition**
   - In F1 25 → `Settings → Telemetry Settings`:
     - `UDP Telemetry`: **On** | `UDP Broadcast Mode`: **Off**
     - `UDP IP Address`: `127.0.0.1` | `UDP Port`: `20777`
     - `UDP Send Rate`: `60Hz` | `UDP Format`: `2025` (or `2026`)
   - Enable in-game **Speech Recognition** to allow Talk-key voice takeover.

3. **Configure AI Mode, Personas, Memory & Radio**
   - Open **AI Engineer → Settings**:
     - Pick your export directory (**Choose Folder…**) and mode (**CLI Agent** / **DeepSeek & OpenAI API** / **MCP Only** / **Both**).
     - **CLI Mode**: Click **Detect CLI & Fetch Models**, then **Auto-Register MCP & Permissions**.
     - **API Mode**: Enter Base URL & API Key, click **Verify API & Fetch Models**, and optionally enable **Native Multimodal Audio Passthrough**.
     - **Personas & Memory**: Enable **Persona Cards** (`.md`) and **Race Memory** if you want custom engineer personalities with automatic post-session summaries and BM25 recall.
     - **Voice & Radio**: Select STT/TTS (24 kHz SAPI/OneCore or Cloud), tune **Radio Voice Volume (20%–400%)**, and optionally enable **Mute Stock Race Engineer Radio (F1 25)**.

4. **Test Before Hitting the Track**
   - Go to **Radio & AI** and click **Test Mic & STT (3s)** or send a text radio prompt to verify responses immediately without launching F1 25.

---

## MCP Server & Developer Docs

The built-in zero-dependency MCP server exposes **10 Tools** (`get_telemetry_summary`, `get_hotlap_csv`, `list_recorded_laps`, `select_hotlap`, `propose_setup_change`, `execute_mfd_command`, `get_command_status`, `get_radio_requests`, `reply_to_radio`, `race_memory`), **5 Resources** (including `f1://memory/index`), and an SSE stream (`GET /api/v1/events`).

- **Streamable HTTP**: `http://127.0.0.1:20779/mcp`
- **Stdio**: `f1-ai-engineer-helper --mcp` (see auto-generated `mcp_config.example.json` in your export directory)
- **AI Bridge & MCP Protocol Spec**: [`docs/ai-bridge-protocol.md`](docs/ai-bridge-protocol.md)
- **Custom CLI Agent Adapter Guide** *(AI-ready spec — hand it to any coding agent to add support for another CLI)*: [`docs/cli-adapter-guide.md`](docs/cli-adapter-guide.md)

---

## Build & Package from Source

```bash
# Run all unit and end-to-end integration tests
cargo test

# Cross-compile Windows (.exe + native DLL) & Linux binaries and package .swoftyaddon
./scripts/package.sh
```

The packaged addon is written to `dist/tasteroid.ai-engineer-telemetry.swoftyaddon`.

---

## Recent Release Highlights

| Version | Highlights |
| :--- | :--- |
| **[v0.6.0](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.6.0)** | Auto-follow bilingual UI (EN/ZH), Engineer Persona Cards (`.md`, up to 8,000 chars), per-persona local Markdown Race Memory with zero-LLM summaries & bilingual BM25 recall (`race_memory` MCP tool + API function calling), and 24 kHz SAPI TTS. |
| **[v0.5.4](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.4)** | Adjustable in-game AI radio volume / gain (`20%`–`400%`) with soft-clipping and instant live effect. |
| **[v0.5.3](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.3)** | Weather change & rain/dry forecast lead-time auto-strategy trigger (`AutoStrategyTrigger::WeatherChange`) + `docs/cli-adapter-guide.md`. |
| **[v0.5.2](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.2)** | AI radio anti-collision queue (450ms cooldown + up to 2x preempted retry) & optional 1-click Stock Race Engineer Mute (~4s live hot-sync). |
| **[v0.5.1](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.1)** | Clear Live MFD vs. Manual Garage Setup boundaries, non-race `wing:*` filtering, deduplicated 3-group `AI Commands` UI & alert highlights. |
| **[v0.5.0](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.0)** | Multi-CLI Agents (Antigravity / Claude Code / Codex / Gemini CLI), 1-click Auto-Register MCP & Permissions, Native Multimodal Audio Passthrough. |
| **[v0.4.0 – v0.4.5](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.4.5)** | Dedicated WinMM `waveIn*` mic worker & `Test Mic & STT (3s)`, silent `whisper-cli.exe`, conditional Settings UI, SAPI/OneCore TTS voices, 5s damage debounce, `live_tyres` & `tyre_sets`, auto race-strategy briefings. |

---

## License

Released under the [MIT License](LICENSE).
