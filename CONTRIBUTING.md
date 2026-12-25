# Contributing to Parget

Thank you for contributing to **Parget** (`com.mayank.parget`)!

## Architectural Rules
Please read [`AGENTS.md`](AGENTS.md) before opening a PR:
1. **Zero WebView**: All UI is 100% native Rust (`wgpu` / `egui`).
2. **Unsafe Isolation**: All `unsafe` Win32/WinRT FFI belongs exclusively in `crates/win-bridge`. All other crates enforce `#![forbid(unsafe_code)]`.
3. **Crash Safety**: Any taskbar hide call must use `win_bridge::TaskbarGuard` RAII drop protection.
4. **License Compatibility**: Dual-licensed `MIT OR Apache-2.0`. Do not introduce GPL/AGPL dependencies.

## Development Workflow
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Localization
Translations live in `locales/<lang>/parget.ftl` using Mozilla Fluent, with `locales/en-US/parget.ftl` as the source of truth. RTL locales (such as `ar`) are supported.

## Community Packages (`.pg*`)
Validate `.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, and `.pgpack` bundles before submission using:
```bash
cargo run -p parget-cli -- package validate path/to/bundle.pgskin
```
