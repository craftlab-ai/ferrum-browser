# Contributing to Ferrum Browser

Obrigado pelo interesse em contribuir com o **Ferrum Browser** (CraftLab AI)!

## Pré-requisitos (Windows 10/11)

- [Rust](https://rustup.rs/) (toolchain MSVC 64-bit, edition 2024)
- Microsoft Edge WebView2 Runtime (já pré-instalado no Windows 11)

## Fluxo de Desenvolvimento

1. Faça um fork e crie uma branch a partir de `main`:
   ```powershell
   git checkout -b feat/minha-melhoria
   ```
2. Antes de abrir o Pull Request, valide os 3 checks obrigatórios:
   ```powershell
   cargo test
   cargo clippy --all-targets -- -D warnings
   cargo build --release
   ```
3. Mantenha o padrão visual **A3 Stealth Monochrome** (suporte completo a tema Preto e Claro Branco) e o orçamento de memória ultraleve do shell `softbuffer` CPU 2D.

## Diretrizes

- Commits claros seguindo Conventional Commits (`feat:`, `fix:`, `perf:`, `docs:`).
- Inclua testes unitários para novas regras do Turbo Shield, SQLite ou parser do Kit Dev.
- Evite dependências CMake desnecessárias ou crates pesados quando a Win32 API / WinHTTP nativa resolver de forma limpa.
