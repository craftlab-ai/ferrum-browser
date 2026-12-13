<div align="center">

<img src="docs/assets/craftlab-mark.svg" alt="CraftLab AI" width="52" height="52" />

# Ferrum Browser

**Ultra-lightweight Windows desktop browser with a 100% native Rust UI shell (`~13 MB RAM`), Chromium WebView2 engine, 6-layer Turbo Shield Pro ad/tracker blocker, and built-in Antigravity Agentic Dev Studio.**

**English** · [**Português (BR)**](README.pt-BR.md)

[![Landing Page](https://img.shields.io/badge/Landing_Page-CraftLab_AI-C8F542?style=for-the-badge&labelColor=121316)](https://craftlab-ai.github.io/ferrum-browser/)
[![Release](https://img.shields.io/github/v/release/craftlab-ai/ferrum-browser?style=for-the-badge&color=F6F7F2&labelColor=121316)](https://github.com/craftlab-ai/ferrum-browser/releases/latest)
[![Windows CI](https://img.shields.io/github/actions/workflow/status/craftlab-ai/ferrum-browser/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=121316)](https://github.com/craftlab-ai/ferrum-browser/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-A1A7B3?style=for-the-badge&labelColor=121316)](LICENSE)

[**⬇ Download Windows Executable (`v0.5.0` · 8.4 MB `.exe`)**](https://github.com/craftlab-ai/ferrum-browser/releases/download/v0.5.0/FerrumBrowser-v0.5.0-win-x64.exe) · [**🌐 Landing Page**](https://craftlab-ai.github.io/ferrum-browser/) · [**▶ HD Demo Video (MP4)**](https://craftlab-ai.github.io/ferrum-browser/assets/ferrum-demo.mp4)

<br />

<img src="docs/assets/ferrum-demo.gif" alt="Ferrum Browser v0.5 Official Demo" width="840" />

</div>

---

## Why Ferrum Browser?

Most modern browsers bundle an entire Chromium or Electron runtime just to render their own tabs and chrome. **Ferrum Browser** cleanly decouples the shell from the web engine:

- **100% Native Rust CPU 2D Shell (`winit 0.30` + `egui 0.38` + `softbuffer 0.4`)**: consumes only **`~13 MB` private RAM** on a New Tab — zero idle DX12/Vulkan GPU heaps for the browser frame.
- **Full Chromium Compatibility (WebView2)**: websites render with full GPU acceleration via Windows' native Edge WebView2 runtime, instantiated strictly on demand (*lazy session restore* + real tab hibernation via `TrySuspend`).
- **A3 Stealth Monochrome Design**: collapsible vertical sidebar (`224px` / `48px` via `Ctrl+B`), numbered vertical tabs (`01`, `02`, ...), local clock, default **Google** search, instant switching between **Stealth Dark (`#0B0C0E`)** and **Crisp White (`#FAFAFA`)** (including Windows 11 DWM chrome), and configurable backdrop textures (**36px Grid**, **Dots**, or **Flat**).
- **Turbo Shield Pro (6 Configurable Privacy Layers)**: native protection against ad networks, trackers/pixels, residual cosmetic ad boxes, GDPR/LGPD cookie banners, URL tracking parameters, and browser fingerprinting.
- **Dev Kit — Antigravity Agentic Studio (`Ctrl+Shift+D` / `F11`)**: turn your browser into an AI-driven coding workspace in **Hybrid Split** (live WebView2 preview side-by-side with the agent) or **Fullscreen** mode, integrated with your official **Antigravity subscription (`agy` CLI — zero API key)** or optional BYOK over native WinHTTP (**Gemini API**, **Local Ollama**, **OpenAI / OpenRouter**).

---

## Memory Benchmark (UI Shell)

| Browser UI Architecture | Private RAM (New Tab) | Binary Size |
| --- | :---: | :---: |
| **Ferrum Browser (Rust + `softbuffer` CPU 2D)** | **`~13 MB`** | **`8.4 MB` `.exe`** |
| Rust GPU UI Shell (`wgpu` DX12) | `~292 MB` | `~14 MB` |
| Electron / Chromium UI Browsers | `350+ MB` | `120+ MB` |

---

## Direct Download (No Terminal Required)

1. Download [**`FerrumBrowser-v0.5.0-win-x64.exe`**](https://github.com/craftlab-ai/ferrum-browser/releases/download/v0.5.0/FerrumBrowser-v0.5.0-win-x64.exe) from [Releases](https://github.com/craftlab-ai/ferrum-browser/releases/latest).
2. Double-click to run on Windows 10/11 (portable standalone binary — requires Microsoft Edge WebView2 Runtime, pre-installed on Windows 11).
3. *(Optional)* Verify file integrity against `SHA256SUMS.txt` on the Release page:
   ```powershell
   Get-FileHash .\FerrumBrowser-v0.5.0-win-x64.exe -Algorithm SHA256
   ```

---

## Real Screenshots (v0.5.0)

| A3 Stealth Dark | Crisp White (`#FAFAFA`) |
| :---: | :---: |
| ![Stealth Dark New Tab](docs/assets/shots/ferrum_a3_dark_newtab.png) | ![Crisp White New Tab](docs/assets/shots/ferrum_a3_light_newtab.png) |
| **Turbo Shield Pro (6 Layers)** | **Dev Kit — Hybrid Split Mode** |
| ![Turbo Shield Settings](docs/assets/shots/ferrum_a3_settings_shield.png) | ![Hybrid Dev Kit](docs/assets/shots/ferrum_dev_hybrid.png) |
| **Antigravity Studio — Fullscreen Dark** | **Antigravity Studio — Fullscreen Light** |
| ![Fullscreen Studio Dark](docs/assets/shots/ferrum_dev_fullscreen_dark.png) | ![Fullscreen Studio Light](docs/assets/shots/ferrum_dev_fullscreen_light.png) |

---

## Turbo Shield Pro — 6 Privacy Layers (`ferrum://settings`)

Each layer can be toggled independently and persists in SQLite WAL (`%LOCALAPPDATA%\FerrumBrowser\ferrum.db`):

1. **Network Ad Blocker**: intercepts ad requests before connecting via `WebResourceRequested` (Google Ads, DoubleClick, Taboola, Outbrain, MGID, regional networks, and ad URL patterns).
2. **Anti-Trackers & Telemetry**: blocks social pixels (Meta, TikTok, LinkedIn, X), Google Analytics, session recorders (Hotjar, Clarity, FullStory), and data brokers.
3. **Cosmetic CSS Filter**: injects lightweight CSS on document creation to hide leftover empty ad containers.
4. **Cookie & GDPR/LGPD Banner Removal**: hides intrusive consent popups (OneTrust, Cookiebot, Didomi) and restores page scrolling.
5. **Tracking Query Parameter Stripping**: strips 35+ hidden tracking query params (`utm_*`, `fbclid`, `gclid`, `ttclid`, `igshid`, etc.) on `NavigationStarting`.
6. **Anti-Fingerprinting + GPC / Strict Tracking**: enables Chromium's `COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT`, injects `Sec-GPC: 1` and `DNT: 1` HTTP headers, and mitigates Canvas, Battery, and Topics API fingerprinting.

---

## Dev Kit — Antigravity Agentic Studio

Enable in `ferrum://settings` (`04 / KIT DEV & ANTIGRAVITY STUDIO`) or press **`Ctrl+Shift+D`**:

- **Official Antigravity Subscription Integration (Zero API Key)**: connects natively through the documented `agy` CLI (`--print --output-format json --conversation <id>`) with model switching (`Gemini 4 Hydrogen/Neon`, `Claude Sonnet/Opus 5.5`) and modes (`Turbo`, `Plan`, `Edits`).
- **Optional BYOK Providers (Native WinHTTP)**: Gemini API, Local Ollama, and OpenAI / OpenRouter — with zero external TLS crate bloat.
- **Hybrid Split & Borderless Fullscreen (`F11`)**: inspect your live WebView2 preview side-by-side with the agent or expand into a distraction-free fullscreen studio.
- **Built-in Developer Utilities**: SQLite-persisted conversation history (`dev_conversations` / `dev_messages`), path-safe workspace explorer & file editor, async PowerShell terminal, and live **Web JS Console** error bridge.

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+B` | Collapse / expand vertical sidebar |
| `Ctrl+Shift+D` | Toggle Dev Kit (Antigravity Agentic Studio) |
| `F11` | Toggle borderless Fullscreen |
| `Ctrl+Shift+S` | Toggle Turbo Shield Pro globally |
| `Ctrl+T` / `Ctrl+Shift+N` | Instant New Tab (`0 MB`) / New Private Tab (InPrivate) |
| `Ctrl+W` / `Ctrl+Shift+T` | Close tab (pinned protected) / Reopen last closed tab |
| `Ctrl+Shift+P` / Double-click | Pin / unpin active tab |
| `Ctrl+L` / `Ctrl+D` / `Ctrl+F` | Focus address bar / Bookmark / Find in page |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / Zoom out / Reset zoom |
| `Alt+←` / `Alt+→` / `F5` | Back / Forward / Reload |
| `Ctrl+Tab` / `Ctrl+1..9` | Switch tabs |
| `F12` | Open Chromium DevTools |

---

## CLI Flags & Building from Source

```powershell
# Build & test locally (Windows 10/11 + Rust MSVC)
git clone https://github.com/craftlab-ai/ferrum-browser.git
cd ferrum-browser
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release

# Launch with optional CLI flags
.\target\release\ferrum-browser.exe --theme light
.\target\release\ferrum-browser.exe --dev-full --workspace "C:\my-project"
```

---

## License

Licensed under the **MIT License**. See [LICENSE](LICENSE) for details. Built in public by [**CraftLab AI**](https://craftlab-ai.github.io/).
