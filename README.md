<div align="center">

# Pane

**Ultra-lightweight native Windows 11 Smart Dock, Dynamic Island & Floating Desktop Widgets — written in 100% pure Rust.**

*Zero Electron. Zero WebView2. Pure Direct3D 11 + Direct2D + DirectComposition + HLSL Liquid Glass.*

[![Build](https://github.com/adiljeddiradja/Pane/actions/workflows/ci.yml/badge.svg)](https://github.com/adiljeddiradja/Pane/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2011%20x64-0078D4?logo=windows11)](https://www.microsoft.com/windows)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

</div>

---

## Highlights

- **Real-Time Liquid Glass Shader (`HLSL`)** — True GPU backdrop refraction and dual-pass frosted glass blur via DXGI Desktop Duplication + Direct3D 11 + DirectComposition with per-pixel alpha transparency (no grey DWM boxes).
- **Native Smart Dock & Taskbar Replacement** — Uniform squircle glass app tiles, 64 FPS spring hover magnification, Pin / Unpin persistence, automatic **PWA detection & crisp 64×64 icon extraction** (Chrome / Brave / Edge), and optional full Windows taskbar replacement with automatic restore on exit.
- **Live GPU Window Previews & 60 FPS Zoom Transitions** — Hover any running app icon to preview its live window via `DwmRegisterThumbnail` (with quick close), and click to smoothly zoom-open or zoom-minimize with zero flicker.
- **Interactive Dynamic Island** — Compact top-center glass pill that expands on hover or media playback, featuring live SMTC controls, audio equalizer, and a drag-and-drop **Quick File Shelf**.
- **Rainmeter-Style Floating Desktop Widgets** — Always-on-desktop transparent layer (`HWND_BOTTOM`) with 6 built-in real-time widgets, free drag & drop, 16px snap-to-grid, lock position, per-widget right-click theming, and Zen Mode:
  1. **Giant Clock & Date** (*Stacked Bold*, *Split Modern*, *Analog Glass* + dynamic greeting)
  2. **Monthly Glass Calendar** (live `< >` month navigation & weekend tint)
  3. **Live Weather & 3-Day Forecast** (real-time Open-Meteo API + humidity)
  4. **System Telemetry** (CPU, RAM, Drive `C:\`, Network speed & sparkline)
  5. **Now Playing Vinyl** (SMTC album art, visualizer & playback controls)
  6. **Quick Sticky Notes & To-Do List** (type directly on desktop, auto-saved)
- **Fast Fuzzy Start Menu & Glass Popovers** — Instant ranked fuzzy + acronym search (`vsc` → *Visual Studio Code*, `tm` → *Task Manager*), keyboard arrow navigation (`↑↓←→`, `Enter`, `Esc`), plus native glass popovers for Wi-Fi, Bluetooth, Audio Output switching, Weather, Calendar, and System Monitor.
- **Reliable Auto-Start on Boot** — Dual-registered via Windows `Run` registry + Startup shortcut with boot shell readiness wait & GPU retry.

---

## Architecture

Pane is organized as a modular 6-crate Cargo workspace with strict separation between platform Win32 interop, GPU rendering, widget data, UI layout, and the application runtime:

```mermaid
graph TD
    App["pane-app (Win32 Event Loop & Window Orchestrator)"] --> UI["pane-ui (Dock, Island, Popovers, Preview, Customizer, Desktop Widgets)"]
    App --> Widgets["pane-widgets (Background Worker & Real-Time Providers)"]
    App --> Render["pane-render (Direct3D 11, Direct2D 1.1, DirectWrite, DComp, HLSL)"]
    App --> Win32["pane-win32 (DWM, SMTC, Audio, Wi-Fi, BT, PWA Icons, Startup, Taskbar)"]
    UI --> Render
    UI --> Widgets
    UI --> Core["pane-core (State, Config, Spring Physics, Layout, Theme Tokens)"]
    Widgets --> Win32
    Widgets --> Core
    Render --> Core
    Win32 --> Core
```

| Crate | Responsibility |
| :--- | :--- |
| `pane-core` | App & desktop widget configs (`serde`), spring animation engine, layout math, theme tokens |
| `pane-win32` | Native Win32/WinRT APIs: DXGI Desktop Duplication, DWM thumbnails & transitions, SMTC, CoreAudio, Wi-Fi/BT, PWA icon extraction, startup registry, taskbar guard |
| `pane-render` | Direct3D 11 + Direct2D 1.1 + DirectWrite + DirectComposition surfaces & `liquid_glass.hlsl` refraction pipeline |
| `pane-widgets` | Asynchronous background worker polling real-time telemetry, media, apps, weather (Open-Meteo), and screen time |
| `pane-ui` | Pure Direct2D renderers & hit-testers for Dock, Dynamic Island, Popovers, Live Window Preview, Customizer, and Desktop Widgets |
| `pane-app` | Single-instance native Win32 executable (`pane.exe`), window procedures, global hotkeys, and system tray |

---

## Building from Source

### Prerequisites
- **Windows 11 (x64)**
- **Rust toolchain** (`stable-x86_64-pc-windows-msvc`) — install via [rustup.rs](https://rustup.rs/)
- **Visual Studio 2022 Build Tools** (Desktop development with C++ & Windows 10/11 SDK)

### Build & Run
```powershell
git clone https://github.com/adiljeddiradja/Pane.git
cd Pane
cargo build --release
.\target\release\pane.exe
```

Release builds are configured with LTO, `opt-level = "z"`, single codegen unit, and symbol stripping for a compact, fast standalone binary.

---

## Controls & Shortcuts

| Action | Shortcut / Gesture |
| :--- | :--- |
| Toggle Dock visibility | `Alt + Space` |
| Open Customize Pane (Dock & Desktop Widgets) | `Ctrl + Alt + W` or Tray → **Customize Dock & Widgets...** |
| Pin / Unpin / Close app | Right-click any app icon on the dock |
| Live Window Preview | Hover any running app icon on the dock |
| Start Menu fuzzy search | Click Start icon → type directly (`↑↓←→` navigate, `Enter` open, `Esc` close) |
| Move / Customize Desktop Widget | Drag widget on wallpaper; right-click for Scale, Style, Lock, Snap-to-Grid |
| Zen Mode (hide all desktop widgets) | Tray → **Desktop Widgets: Zen Mode** |
| Restore Windows Taskbar | Tray → **Restore Windows Taskbar** (also automatic on exit) |

---

## Configuration

All settings are saved atomically in JSON under `%APPDATA%\pane\`:

- `%APPDATA%\pane\config.json` — Dock layout, theme, opacity, pinned/unpinned apps, weather city, auto-hide, auto-start, calendar events, and to-dos.
- `%APPDATA%\pane\desktop_widgets.json` — Positions, scale, glass styles, clock style, lock states, snap-to-grid, and sticky notes.

---

## Contributing

Contributions, bug reports, and feature ideas are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

Licensed under the [MIT License](LICENSE).
