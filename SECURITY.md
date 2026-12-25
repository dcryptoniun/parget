# Security Policy

## Supported Versions
Only the latest minor release of **Parget** (`com.mayank.parget`) receives security fixes.

## Reporting a Vulnerability
Please **do not** open public GitHub issues for security vulnerabilities—especially regarding:
- WASM/Rhai plugin sandbox escapes (`.pgplug`)
- Path traversal or ZIP-bomb issues in `.pg*` package extraction
- Auto-updater Ed25519 / SHA-256 verification bypasses
- Privilege or `TaskbarGuard` recovery failures

Use **GitHub Security Advisories** on the repository to report vulnerabilities privately. Include reproduction steps, affected crate/version, and potential impact.

## Security Architecture
- All `unsafe` FFI is isolated inside `crates/win-bridge`.
- `.pgplug` plugins run in a fuel-metered `wasmi` WASM sandbox or restricted Rhai engine with explicit capability grants (`read_sensors`, `audio_fft`, `http_get(domain)`, `media_control`).
- Archive extraction enforces canonical path checks, rejects absolute/parent-traversal paths, and enforces maximum uncompressed size limits.
- Runtime auto-updates verify both Ed25519 signature and SHA-256 digest before staging, with automatic rollback if startup health check fails.
