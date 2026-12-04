<div align="center">

<img src="assets/brand/pane-logo.png" alt="Pane Logo" width="112" />

# Pane

**Ultra-lightweight native Windows 11 Smart Dock, Dynamic Island & Floating Desktop Widgets — written in 100% pure Rust.**

*Zero Electron. Zero WebView2. Pure Direct3D 11 + Direct2D + DirectComposition.*

[![Download Latest Release](https://img.shields.io/badge/Download-pane.exe%20(Windows%2011%20x64)-0A84FF?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/adiljeddiradja/Pane/releases/latest)

[![Release](https://img.shields.io/github/v/release/adiljeddiradja/Pane?label=Latest%20Release&color=30D158)](https://github.com/adiljeddiradja/Pane/releases/latest)
[![Build](https://github.com/adiljeddiradja/Pane/actions/workflows/ci.yml/badge.svg)](https://github.com/adiljeddiradja/Pane/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

<br/>

<img src="assets/preview/desktop-overview.jpg" alt="Pane Desktop Overview" width="100%" />

</div>

---

## Preview

| Dock & Dynamic Island Customizer | Rainmeter-Style Desktop Widgets |
| :---: | :---: |
| <img src="assets/preview/customizer-dock.jpg" alt="Customize Pane — Dock & Island" width="100%" /> | <img src="assets/preview/customizer-widgets.jpg" alt="Customize Pane — Desktop Widgets" width="100%" /> |

---

## Download & Install

1. Go to the **[Latest Release](https://github.com/adiljeddiradja/Pane/releases/latest)** page.
2. Download **`pane.exe`** (standalone portable executable — no installer required).
3. Double-click **`pane.exe`** to launch. Pane automatically configures auto-start on boot and safely restores the Windows taskbar whenever you exit.

> **Note:** On first run, Windows SmartScreen may show a notice for unsigned open-source binaries. Click **More info → Run anyway** (or build directly from source below).

---

## Highlights

- **Per-Pixel Liquid Glass Rendering** — Pure Direct3D 11 + Direct2D 1.1 + DirectComposition transparency with zero grey DWM boxes and full visibility in screenshots & screen sharing.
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

---

## Meet Pani

<div align="center">

<img src="assets/brand/pane-mascot.png" alt="Pani — Pane Mascot" width="220" />

**Pani** is Pane's frosted-glass desktop companion — lightweight, translucent, and always keeping your Windows 11 desktop tidy.

</div>

---

## Contributing

Contributions, bug reports, and feature ideas are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

Licensed under the [MIT License](LICENSE).
