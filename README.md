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
  <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20C%2B%2B23-dea584?style=flat-square" alt="Rust + C++23" />
  <img src="https://img.shields.io/badge/MCP-Streamable%20HTTP%20%2B%20Stdio-00b894?style=flat-square" alt="MCP Server" />
</p>

<p align="center">
  A native <b>Swofty Launcher</b> addon that transforms F1 25's 60Hz UDP telemetry into structured AI-ready summaries, pairs it with a built-in <b>MCP Server & Multi-CLI / API Race Engineer</b>, and bridges live voice team radio plus in-race MFD & pit-stop execution directly inside the game.
</p>

> [!IMPORTANT]
> **Single-Player Offline Only**: This addon bundles a native C++ game plugin (`native/ai_engineer_radio.dll`) for in-game team radio and live MFD execution. Enable it only in a **single-player offline Profile** in Swofty Launcher, and switch back to your stock Profile before going online. It never patches `F1_25.exe` and never modifies save files.

---

## Visual Overview

<p align="center">
  <img src="docs/images/feature-showcase-en.jpg" alt="F1 25 AI Engineer Telemetry v0.5.2 Feature Showcase" width="100%" />
</p>

---

## Architecture & Data Flow

```mermaid
flowchart LR
  subgraph Game["F1 25 / 2026 Season Pack"]
    UDP["60Hz UDP Telemetry<br/>(Port 20777)"]
    DLL["Native C++ Plugin<br/>(ai_engineer_radio.dll)<br/>Talk Key · MFD · Radio Queue · Mute"]
  end

  subgraph Addon["Swofty Addon (Rust Helper)"]
    PIPE["Telemetry Pipeline<br/>summary.json & hotlap.csv<br/>Auto-Strategy Triggers"]
    HUB["Radio Hub & Command Bridge<br/>Live MFD vs. Garage Guardrails"]
    MCP["Built-in MCP Server<br/>(HTTP :20779 + --mcp Stdio)"]
    VOICE["Voice Engine<br/>WinMM Mic · STT / Multimodal<br/>SAPI / OneCore / Cloud TTS"]
  end

  subgraph AI["AI Race Engineer Backends"]
    CLI["CLI Agents<br/>Antigravity · Claude Code<br/>Codex · Gemini CLI"]
    API["OpenAI / DeepSeek API<br/>(Text + Native Audio Input)"]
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

## Core Features

### 1. In-Game Voice Team Radio & Anti-Collision Queue (`v0.5.2`)
- **Native Talk-Key Takeover (`swofty::voice`)**: Hold your wheel/controller's native F1 25 Talk button and speak freely in Chinese or English (stock commands like `Box this lap` continue working seamlessly).
- **Anti-Collision Radio Queue + Preempted Auto-Retry (Always On)**:
  - Subscribes to `speech.line`, `speech.line.timed`, and `speech.line.end` to track stock engineer audio duration accurately — AI replies automatically wait until stock chatter ends plus a **450ms cooldown** before speaking.
  - Monitors `radio.line.end`: if an urgent stock call preempts/drops an AI message mid-playback, the plugin preserves the audio and automatically **retries once the channel clears (up to 2x)**.
- **Optional 1-Click Stock Engineer Mute**:
  - Toggle **Mute Stock Race Engineer Radio (F1 25)** in **AI Engineer → Settings** or Swofty native options (off by default). Uses `speech::mute("engineer", CATEGORY_RADIO)`, hot-syncs in-game within **~4 seconds** without restarting, and automatically restores stock radio on unload.
- **No-Mic Quick Triggers**: Built-in in-game `AI ENGINEER` MFD page with instant `AI SETUP DIAG`, `AI PIT & WEATHER`, and `AI PACE & ERS` shortcuts.
- **Reliable Mic & Customizable Voice Output**: Dedicated Windows WinMM `waveIn*` worker thread, 1-click **Test Mic & STT (3s)** diagnostic, selectable Windows **SAPI / OneCore** offline voices with adjustable `tts_rate` (or Cloud TTS), plus customizable engineer personas (`terse`, `technical`, `friendly`, or `custom`).

### 2. Multi-CLI Agents, API Backends & Native Multimodal Audio (`v0.5.0`)
| Mode | Supported Backends | Key Capabilities |
| :--- | :--- | :--- |
| **CLI Agent** | **Antigravity (`agy`)**, **Claude Code (`claude`)**, **OpenAI Codex (`codex`)**, **Gemini CLI (`gemini`)** | Auto-detect binary & fetch models, **1-click Auto-Register MCP & Permissions** (non-destructive merge), silent background runs with live session resume (`--resume` / `codex exec resume`), and post-race handoff command. |
| **API Mode** | **DeepSeek / OpenAI-Compatible APIs** (Gemini, GPT-4o, Qwen, etc.) | **Verify API & Fetch Models** dropdown; supports **Native Multimodal Audio Passthrough** (sends silence-filtered `16kHz` WAV directly via `input_audio` to skip STT latency and records `heard_transcript`). |
| **MCP Only** | Any MCP Client (IDE, Desktop, Custom) | Exposes **9 MCP Tools**, **4 Resources**, and SSE event stream (`GET /api/v1/events`) over Streamable HTTP (`127.0.0.1:20779/mcp`) or `--mcp` Stdio. |
| **Both** | CLI / API + External MCP | Run automated voice radio alongside external MCP tooling simultaneously. |

### 3. Clear Execution Boundaries: Live MFD vs. Manual Garage Setup (`v0.5.1`)
AI suggestions are strictly categorized so the engineer never falsely claims it modified garage-only car setup sliders in-game:

| Category in `AI Commands` | Execution Behavior | Examples |
| :--- | :--- | :--- |
| **LIVE MFD / PIT STOP** | Auto-executed in-game on the main thread / pit queue | Brake bias, on/off-throttle differential, fuel mix, next pit tyre compound (`Wet`/`Inter`/`Soft`/`Medium`/`Hard`), pit front wing (`up`/`down`/`balance`), next pit tyre pressures, `Box this lap`, strategy confirm/keep |
| **GARAGE SETUP** | Manual adjustment in F1 25 Car Setup screen (highlighted with clear warning above `Mark as Applied`) | Front/rear wings, suspension, ARBs, ride height, camber/toe, brake pressure, engine braking, ballast, fuel load |
| **DRIVER WHEEL / ADVISORY** | Driver recommendation only | ERS deployment mode and tactical driving advice |

- **Non-Race Filtering**: Automatically filters race-only `wing:*` pit voice commands during Practice, Qualifying, and Time Trial to eliminate `voice:'wing:up' -> not active` noise.
- **Deduplicated Diffs & Alerts**: Merges duplicate live MFD diffs and automatically highlights execution logs in warning style if any item fails or is inactive.

### 4. Auto Race-Strategy Briefings (`v0.4.0+`)
- Active only during Races / Sprints (automatically skips formation lap, pause, spectator, and finished/DNF states).
- **5 Smart Triggers**:
  1. **Periodic Interval** (default every 10 laps, 30s quiet window after urgent alerts)
  2. **Safety Car / VSC** (dual-channel deduplication + VSC → Full SC escalation)
  3. **Red Flag** (free tyre change & wing repair reminder)
  4. **New Car Damage / PU Fault / Blowout** (**5-second trailing debounce** coalesces multi-part crashes into one fresh briefing; immediate trigger on engine blowout/seizure; cancelled on flashback/repair)
  5. **Final N Laps Push / Defend** (single trigger)
- **Voice-Only Safety Default**: `auto_strategy_allow_mfd_actions = false` prevents autonomous pit calls unless you explicitly opt in.

### 5. Dual-Protocol 60Hz Telemetry Export (`summary.json` & `hotlap.csv`)
- **Full Compatibility**: Seamlessly parses both **F1 25 (`2025` format, 22 cars)** and **2026 Season Pack (`2026` format, 24 cars, quantized `int16` G-forces)** plus Swofty custom track names.
- **Rich Telemetry Coverage**:
  - **Environment & Forecast**: Track/air temperature, current weather, multi-horizon `weather_forecast` (`rain_percentage`, temp deltas, accuracy), SC/VSC/Red Flag counters, pit window, and full `PacketCarSetupData`.
  - **Tyres & Chassis**: Live top-level `live_tyres` snapshot (available even on Lap 1), dynamic hot `pressure_psi`, surface/inner temps, wear & per-lap delta, brake temps, slip ratio/angle, suspension & aero ride heights (`rl/rr/fl/fr`), and `tyre_sets` (`PacketTyreSetsData`, ID 12) summarizing new/used compounds and lap deltas.
  - **Car Damage & Power Unit**: Complete 46B `PacketCarDamageData` (6 aero surfaces, tyre/brake wear & blisters, DRS/ERS faults, gearbox/engine damage, and all 6 PU components `MGU-H`/`ES`/`CE`/`ICE`/`MGU-K`/`TC`).
  - **Fuel, ERS & Gaps**: Per-lap `fuel_used_kg`, `fuel_mix`, ERS deployed/harvested/net balance and mode share, plus low-overhead **P-2..P+2 rival & teammate time deltas** (computed once per lap and refreshed on-demand whenever radio/MCP queries arrive).
  - **Configurable Sampling**: Defaults to `5 Hz` (~400–450 rows/lap, flashback-trimmed); switchable to `10 Hz`, `Every 12 m`, or `Every 15 m` in Settings.

---

## Quick Start (Windows + Swofty Launcher)

1. **Install the Addon**
   - Download `tasteroid.ai-engineer-telemetry.swoftyaddon` from the [Latest Release](https://github.com/TAsteroid/F1-25-telemetry-record/releases/latest).
   - Open **Swofty Launcher → Addons**, install the file, and enable it inside a **single-player offline Profile**.
   - Open **AI Engineer** in the left sidebar and confirm status pills show `LISTENING :20777` and `MCP :20779`.

2. **Enable F1 25 UDP Telemetry & Voice Recognition**
   - In F1 25, go to `Settings → Telemetry Settings`:
     - `UDP Telemetry`: **On** | `UDP Broadcast Mode`: **Off**
     - `UDP IP Address`: `127.0.0.1` | `UDP Port`: `20777`
     - `UDP Send Rate`: `60Hz` | `UDP Format`: `2025` (or `2026`)
   - Enable in-game **Speech Recognition** to allow Talk-key voice takeover.

3. **Configure AI Backend, Voice & Radio Mute**
   - Open **AI Engineer → Settings**:
     - Pick your export folder (**Choose Folder…**) and mode (**CLI Agent** / **DeepSeek & OpenAI API** / **MCP Only** / **Both**).
     - **CLI Mode**: Click **Detect CLI & Fetch Models**, then click **Auto-Register MCP & Permissions**.
     - **API Mode**: Enter Base URL & API Key, click **Verify API & Fetch Models**, and optionally enable **Native Multimodal Audio Passthrough**.
     - **Voice & Radio**: Select STT (Windows Native / Local `whisper-cli.exe` / Cloud STT / Multimodal) and TTS voice; optionally enable **Mute Stock Race Engineer Radio (F1 25)** for an AI-only radio channel.

4. **Test Before Hitting the Track**
   - Go to **Radio & AI** and click **Test Mic & STT (3s)** or send a text radio prompt to verify responses immediately without launching F1 25.

---

## MCP Server & Protocol

The addon embeds a zero-dependency MCP server exposing **9 Tools** (`get_telemetry_summary`, `get_hotlap_csv`, `list_recorded_laps`, `select_hotlap`, `propose_setup_change`, `execute_mfd_command`, `get_command_status`, `get_radio_requests`, `reply_to_radio`), **4 Resources**, and an SSE stream (`GET /api/v1/events`).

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
| **[v0.5.2](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.2)** | AI radio anti-collision queue (450ms cooldown + up to 2x preempted retry) & optional 1-click Stock Race Engineer Mute (~4s live hot-sync). |
| **[v0.5.1](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.1)** | Clear Live MFD vs. Manual Garage Setup boundaries, non-race `wing:*` filtering, deduplicated 3-group `AI Commands` UI & alert highlights. |
| **[v0.5.0](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.5.0)** | Multi-CLI Agents (Antigravity / Claude Code / Codex / Gemini CLI), 1-click Auto-Register MCP & Permissions, Native Multimodal Audio Passthrough. |
| **[v0.4.5](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.4.5)** | Dedicated WinMM `waveIn*` mic worker thread, `Test Mic & STT (3s)` diagnostics, and silent `whisper-cli.exe` launch (`CREATE_NO_WINDOW`). |
| **[v0.4.0 – v0.4.3](https://github.com/TAsteroid/F1-25-telemetry-record/releases/tag/v0.4.3)** | Conditional Settings UI, model picker, Windows SAPI/OneCore TTS voices, 5s damage debounce, customizable engineer styles, `live_tyres` & `tyre_sets`, auto race-strategy briefings. |

---

## License

Released under the [MIT License](LICENSE).
