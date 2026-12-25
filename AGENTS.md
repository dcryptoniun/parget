# AGENTS.md — AI Coding Guardrails for Parget

These rules are mandatory for every human and AI contributor working on **Parget** (`com.mayank.parget` / `mayank.parget`).

## 1. Zero WebView
- Never add WebView2, Tauri, Electron, CEF, or any embedded browser engine to any crate.
- All UI surfaces, overlays, widgets, Dock, Island, and Control Hub must be 100% native Rust (GPU-accelerated via `wgpu` / `egui`).

## 2. Unsafe Isolation
- **All** `unsafe` Win32/WinRT FFI code lives strictly inside `crates/win-bridge`.
- Every other crate in the workspace **must** declare `#![forbid(unsafe_code)]` at its crate root.
- Do not relax `#![forbid(unsafe_code)]` without an explicit architectural RFC.

## 3. Performance Budget
- Target idle CPU: **< 0.5%** (excluding active video/shader wallpaper worker).
- Target idle RAM: **< 45 MB** (excluding active video/shader wallpaper worker).
- Never busy-loop. Use `anim-engine::FramePacer` idle-sleep state and event-driven wakeups.
- Automatically fall back to software/CPU rendering when GPU queues saturate or no hardware adapter is available.

## 4. Crash Safety
- Every operation that hides `Shell_TrayWnd` or `Shell_SecondaryTrayWnd` **must** hold a `win_bridge::TaskbarGuard` RAII drop guard that restores the stock Windows taskbar on normal exit, error unwind, or panic.
- Global panic hotkey `Ctrl+Alt+Shift+R` must always restore stock Windows taskbar state immediately.
- Hold `Shift` during launch to enter Safe Mode (no dock hiding, no plugins, no autostart wallpapers).

## 5. Branding & Scope
- Reverse-DNS package ID: `com.mayank.parget`
- MSIX package identity: `mayank.parget`
- File association ProgIDs: `mayank.parget.<ext>` (`.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, `.pgpack`)
- Winget packaging and CI code-signing automation are intentionally omitted.
- Avoid AGPL/GPL dependencies; workspace is dual-licensed `MIT OR Apache-2.0`.

## 6. Quality Gate
Every change must pass:
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
