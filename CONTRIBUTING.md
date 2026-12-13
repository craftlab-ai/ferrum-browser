# Contributing to Ferrum Browser

Thank you for your interest in contributing to **Ferrum Browser** (CraftLab AI)!

## Prerequisites (Windows 10/11)

- [Rust](https://rustup.rs/) (64-bit MSVC toolchain, edition 2024)
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11)

## Development Workflow

1. Fork the repository and create a branch from `main`:
   ```powershell
   git checkout -b feat/my-improvement
   ```
2. Run all required checks before opening a Pull Request:
   ```powershell
   cargo test
   cargo clippy --all-targets -- -D warnings
   cargo build --release
   ```
3. Preserve the **A3 Stealth Monochrome** design system (full Dark & Crisp White theme parity) and the ultra-lightweight `softbuffer` CPU 2D shell RAM budget.

## Guidelines

- Use Conventional Commits (`feat:`, `fix:`, `perf:`, `docs:`).
- Add unit tests for new Turbo Shield rules, SQLite persistence logic, or Dev Kit parsers.
- Avoid heavy CMake dependencies when native Win32 APIs / WinHTTP solve the task cleanly.
