## Summary
Describe the changes and link any related issue.

## Checklist
- [ ] Zero WebView / Electron / Tauri introduced
- [ ] No `unsafe` added outside `crates/win-bridge`
- [ ] Taskbar hiding changes preserve `TaskbarGuard` RAII drop restoration
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
