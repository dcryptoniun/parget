# Parget

> **Sculpt your Windows desktop. 100% Native Rust.**

Parget (`com.mayank.parget` / MSIX: `mayank.parget`) is a 100% native Rust, zero-WebView, GPU-accelerated Windows desktop customization suite by **GerStudio** (Lead Developer: **Mayank Meena**). It unifies the capabilities of **Rainmeter**, **Lively Wallpaper**, **TranslucentTB**, **MyDockFinder**, and **Dynamic Island** apps without replacing `explorer.exe` and without DLL injection.

## Highlights

- **Zero WebView / Zero Electron**: Native `wgpu` + `egui` UI, `anim-engine` damped spring physics with **0% GPU idle-sleep**.
- **Strict Unsafe Isolation**: All Win32/WinRT FFI lives strictly inside `crates/win-bridge`; every other crate enforces `#![forbid(unsafe_code)]`.
- **Crash-Safe Taskbar Management**: RAII `TaskbarGuard` restores `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` on exit or panic, plus global panic hotkey `Ctrl+Alt+Shift+R` and `Shift`-on-launch Safe Mode.
- **`.pg*` Package Ecosystem** (`ProgID: mayank.parget.*`):
  - `.pgskin` — Desktop Widget & Meter packs (with visual Widget Studio)
  - `.pgwall` — Live Wallpaper bundles (WGSL shaders, video metadata, 2.5D depth parallax, slideshows)
  - `.pgtheme` — Global Theme & Design Tokens
  - `.pgplug` — Sandboxed WASM (`wasmi`, fuel-metered) & Rhai plugins with explicit capability grants
  - `.pgpack` — All-in-One Suite Preset / Backup

## Workspace Layout

| Crate | Purpose |
|---|---|
| `parget-core` | Branding (`mayank.parget` / `com.mayank.parget`), config schema, profiles, IPC protocol, `.pg*` ZIP archive parser/builder/validator, Fluent i18n, Ed25519 update-manifest verifier |
| `win-bridge` | Isolated Win32/WinRT FFI (Win11 24H2 `Progman` worker parenting, `SHAppBarMessage`, `Win+D` survival, `TaskbarGuard`, GSMTC, sparse MSIX, lockscreen API) + safe cross-platform fallback backend |
| `anim-engine` | Damped spring physics (`stiffness`, `damping`, `mass`), easing curves, VSync frame pacer, idle-sleep detection |
| `data-engine` | Rainmeter-style Measures (CPU/RAM/Disk/Net/Battery/GPU via `sysinfo`, WASAPI/synthetic FFT via `rustfft`, GSMTC media, HTTP poller, math expression evaluator, GlazeWM/Komorebi IPC parsers) |
| `plugin-host` | Sandboxed WASM (`wasmi`) & Rhai plugin execution, declarative UI tree output, strict capability enforcement |
| `module-island` | Dynamic Island state machine (Hidden/OLED-safe, Compact, Expanded, Thin Line) & modules (Media, Notifications, HUD, Clipboard, File Shelf, Pomodoro, Quick Notes) |
| `module-dock` | Glass Dock (spring magnification), Modern Taskbar, Top Status Bar (YASB-style), TranslucentTB-style context-aware surfaces, `SHAppBarMessage` reservation |
| `module-widgets` | Desktop widget canvas, Meters (Text, Shapes, Arcs/Gauges, Bars, Histograms, Images, Icons, Buttons, Sliders), snap-to-grid, Widget Studio model, `.pgskin` export/import |
| `module-lockscreen` | Two-tier safe lockscreen (WinRT dynamic lockscreen wallpaper compositor + ambient screensaver state/layout) |
| `module-fonts` | System Fonts manager: pure-Rust TrueType (`sfnt`) inspector, identity cloner, line-metric normalizer, sibling weight auto-detection, verified backup/apply/restore workflow, and curated open-source font catalog |
| `ui-hub` | Native `eframe`/`egui` Control Hub, `.pg*` Package Installer modal, Community Registry browser, Tray controller, Auto-Updater with rollback, Quick Command Palette (`Alt+Space`), Simple/Power mode |
| `worker-wallpaper` | Isolated `wgpu` wallpaper renderer (WGSL shaders with Shadertoy-compatible uniforms, video frame pipeline, 2.5D depth parallax, smart pause rules, GPU-to-CPU fallback) |
| `worker-screensaver` | Native screensaver binary (`parget-saver` / `parget-saver.scr` CLI flags `/s`, `/c`, `/p`) |
| `parget-cli` | `parget` CLI for automation, wallpaper/profile control, `.pg*` packaging/validation, update manifest signing/verification, and sample bundle generation |

## Quick Start

```bash
# Run full quality gate
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Inspect CLI commands
cargo run -p parget-cli -- --help

# Generate sample .pg* packages (skin, wall, theme, plug, pack)
cargo run -p parget-cli -- samples generate ./samples

# Launch Control Hub (native GPU UI)
cargo run -p ui-hub
```

## Packaging Notes
- Included: Sparse MSIX manifest (`packaging/sparse-msix/AppxManifest.xml`, identity `mayank.parget`), WiX installer definition (`packaging/wix/Parget.wxs`, `.pg*` ProgIDs `mayank.parget.*`), Portable ZIP bundler script, Scoop/Chocolatey templates (optional).
- Intentionally omitted per project scope: **Winget** manifests/automation and **CI code-signing automation** (SignPath / Azure Trusted Signing).

## License
Dual-licensed under **MIT** or **Apache-2.0**.
