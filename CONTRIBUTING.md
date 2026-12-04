# Contributing to Pane

Thank you for your interest in contributing to **Pane**!

## Development Setup

1. Install Rust (`x86_64-pc-windows-msvc`) and Visual Studio 2022 Build Tools with the Windows 11 SDK.
2. Clone the repository:
   ```powershell
   git clone https://github.com/adiljeddiradja/Pane.git
   cd Pane
   ```
3. Build and test locally:
   ```powershell
   cargo check --workspace
   cargo build --release
   ```

## Design Principles

- **100% Native Rust & Win32/DirectX** — No Electron, WebView2, or heavy web runtimes.
- **Zero Dummy Data** — Every widget and popover reflects live OS or API telemetry.
- **Low Idle Footprint** — Keep animations event-driven so idle CPU stays near 0%.
- **Safe System Integration** — Always restore Windows taskbar state cleanly on exit or panic.

## Pull Requests

1. Fork the repository and create a descriptive feature branch (`feat/...` or `fix/...`).
2. Ensure `cargo build --release` succeeds with zero errors.
3. Keep commits clean and focused, and describe what changed and how you tested it on Windows 11.
