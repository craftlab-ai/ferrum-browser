<div align="center">

<img src="docs/assets/craftlab-mark.svg" alt="CraftLab AI" width="52" height="52" />

# Ferrum Browser

**Navegador desktop ultraleve para Windows com interface 100% nativa em Rust (`~13 MB RAM`), motor Chromium (WebView2), bloqueador Turbo Shield Pro em 6 camadas e Kit Dev Antigravity Studio integrado.**

*Lightweight Windows desktop web browser built with a native Rust CPU 2D shell (`egui` + `softbuffer`), Chromium WebView2 engine, 6-layer ad & tracker blocker, and built-in Agentic AI coding studio.*

[![Landing Page](https://img.shields.io/badge/Landing_Page-CraftLab_AI-C8F542?style=for-the-badge&labelColor=121316)](https://craftlab-ai.github.io/ferrum-browser/)
[![Release](https://img.shields.io/github/v/release/craftlab-ai/ferrum-browser?style=for-the-badge&color=F6F7F2&labelColor=121316)](https://github.com/craftlab-ai/ferrum-browser/releases/latest)
[![Windows CI](https://img.shields.io/github/actions/workflow/status/craftlab-ai/ferrum-browser/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=121316)](https://github.com/craftlab-ai/ferrum-browser/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-A1A7B3?style=for-the-badge&labelColor=121316)](LICENSE)

[**⬇ Baixar Executável Windows (`v0.5.0` · 8.4 MB `.exe`)**](https://github.com/craftlab-ai/ferrum-browser/releases/download/v0.5.0/FerrumBrowser-v0.5.0-win-x64.exe) · [**🌐 Landing Page**](https://craftlab-ai.github.io/ferrum-browser/) · [**▶ Vídeo Demo HD (MP4)**](https://craftlab-ai.github.io/ferrum-browser/assets/ferrum-demo.mp4)

<br />

<img src="docs/assets/ferrum-demo.gif" alt="Demonstração ao vivo do Ferrum Browser v0.5" width="840" />

</div>

---

## Por que o Ferrum Browser?

A maioria dos navegadores modernos empacota um runtime completo (ou Electron) apenas para desenhar a própria casca de interface. O **Ferrum Browser** separa os mundos:

- **Shell 100% nativo em Rust (`winit 0.30` + `egui 0.38` + `softbuffer 0.4` CPU 2D)**: consome apenas **`~13 MB` de RAM privada** na Nova Aba — sem heaps DX12/Vulkan ociosos na interface.
- **Motor Web Completo (Chromium WebView2)**: sites continuam 100% compatíveis e acelerados em GPU pelo WebView2 nativo do Windows 11, criado sob demanda (*lazy session restore* + hibernação real via `TrySuspend`).
- **Design A3 Stealth Monochrome**: barra lateral vertical retrátil (`224px` / `48px` via `Ctrl+B`), abas numeradas (`01`, `02`, ...), relógio local, busca padrão no **Google**, alternância instantânea entre **Preto (`#0B0C0E`)** e **Claro Branco (`#FAFAFA`)** (incluindo DWM do Windows 11) e textura de fundo configurável (**Grade 36px**, **Pontos** ou **Liso**).
- **Turbo Shield Pro (6 camadas configuráveis)**: proteção nativa contra anúncios, rastreadores, caixas cosméticas, popups de cookies/LGPD, parâmetros de rastreamento em URLs e fingerprinting.
- **Kit Dev — Antigravity Agentic Studio (`Ctrl+Shift+D` / `F11`)**: transforme o navegador em um ambiente de programação agêntico em modo **Híbrido** (preview ao vivo + IA lado a lado) ou **Tela Cheia**, integrado à assinatura oficial do **Antigravity (`agy` CLI — zero API Key)** ou BYOK via WinHTTP nativo (**Gemini API**, **Ollama Local**, **OpenAI / OpenRouter**).

---

## Benchmark de Memória (Shell UI)

| Arquitetura da Interface | RAM Privada na Nova Aba | Binário |
| --- | :---: | :---: |
| **Ferrum Browser (Rust + `softbuffer` CPU 2D)** | **`~13 MB`** | **`8.4 MB` `.exe`** |
| Shell Rust com backend GPU (`wgpu` DX12) | `~292 MB` | `~14 MB` |
| Browsers / Apps baseados em Electron | `350+ MB` | `120+ MB` |

---

## Download Direto (Sem Terminal)

1. Baixe [**`FerrumBrowser-v0.5.0-win-x64.exe`**](https://github.com/craftlab-ai/ferrum-browser/releases/download/v0.5.0/FerrumBrowser-v0.5.0-win-x64.exe) na aba [Releases](https://github.com/craftlab-ai/ferrum-browser/releases/latest).
2. Execute com duplo clique no Windows 10/11 (portátil — zero instalação obrigatória; requer Microsoft Edge WebView2 Runtime, já incluso no Windows 11).
3. *(Opcional)* Confira a integridade via `SHA256SUMS.txt` disponível na Release:
   ```powershell
   Get-FileHash .\FerrumBrowser-v0.5.0-win-x64.exe -Algorithm SHA256
   ```

---

## Capturas Reais (v0.5.0)

| A3 Stealth Dark | Claro Branco (`#FAFAFA`) |
| :---: | :---: |
| ![Nova Aba Dark](docs/assets/shots/ferrum_a3_dark_newtab.png) | ![Nova Aba Light](docs/assets/shots/ferrum_a3_light_newtab.png) |
| **Turbo Shield Pro (6 Camadas)** | **Kit Dev — Modo Híbrido Split** |
| ![Turbo Shield Settings](docs/assets/shots/ferrum_a3_settings_shield.png) | ![Kit Dev Híbrido](docs/assets/shots/ferrum_dev_hybrid.png) |
| **Antigravity Studio — Tela Cheia Dark** | **Antigravity Studio — Tela Cheia Light** |
| ![Studio Dark](docs/assets/shots/ferrum_dev_fullscreen_dark.png) | ![Studio Light](docs/assets/shots/ferrum_dev_fullscreen_light.png) |

---

## Turbo Shield Pro — 6 Camadas de Privacidade (`ferrum://settings`)

Cada camada pode ser ligada ou desligada individualmente (com persistência em SQLite WAL em `%LOCALAPPDATA%\FerrumBrowser\ferrum.db`):

1. **Bloqueador de Anúncios (Rede)**: intercepta requisições antes da conexão no `WebResourceRequested` (Google Ads, DoubleClick, Taboola, Outbrain, MGID, redes brasileiras e padrões de URL).
2. **Anti-Rastreadores & Telemetria**: bloqueia pixels sociais (Meta, TikTok, LinkedIn, X), Google Analytics, gravadores de sessão (Hotjar, Clarity, FullStory) e corretores de dados.
3. **Filtro Cosmético**: injeta CSS leve na criação do documento para ocultar caixas publicitárias vazias.
4. **Ocultar Popups de Cookies & LGPD**: esconde banners de consentimento (OneTrust, Cookiebot, Didomi) e desbloqueia a rolagem da página.
5. **Limpar Links de Rastreamento**: remove automaticamente 35+ parâmetros ocultos (`utm_*`, `fbclid`, `gclid`, `ttclid`, `igshid`, etc.) no `NavigationStarting`.
6. **Anti-Fingerprinting + GPC / Tracking Estrito**: ativa `COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT`, injeta headers HTTP `Sec-GPC: 1` e `DNT: 1` e aplica proteção contra Canvas, Bateria e Topics API.

---

## Kit Dev — Antigravity Agentic Studio

Ative em `ferrum://settings` (`04 / KIT DEV & ANTIGRAVITY STUDIO`) ou pressione **`Ctrl+Shift+D`**:

- **Integração Oficial com Assinatura Antigravity (Zero API Key)**: conecta automaticamente via CLI oficial `agy` (`--print --output-format json --conversation <id>`) com troca de modelos (`Gemini 4 Hydrogen/Neon`, `Claude Sonnet/Opus 5.5`) e modos (`Turbo`, `Plan`, `Edits`).
- **Provedores Opcionais (BYOK via WinHTTP nativo)**: Gemini API, Ollama Local e OpenAI / OpenRouter — sem bibliotecas TLS pesadas.
- **Modo Híbrido & Tela Cheia (`F11`)**: trabalhe com o preview WebView2 ao vivo lado a lado com o Studio ou expanda para tela cheia sem bordas.
- **Ferramentas Integradas**: histórico de conversas no SQLite (`dev_conversations` / `dev_messages`), explorador/editor de arquivos seguro, terminal PowerShell assíncrono e captura de erros do **Console Web JS** em tempo real.

---

## Atalhos de Teclado

| Atalho | Ação |
| --- | --- |
| `Ctrl+B` | Recolher / Expandir barra lateral vertical |
| `Ctrl+Shift+D` | Abrir / Ocultar Kit Dev (Antigravity Agentic Studio) |
| `F11` | Alternar Tela Cheia sem bordas |
| `Ctrl+Shift+S` | Alternar Turbo Shield Pro global |
| `Ctrl+T` / `Ctrl+Shift+N` | Nova aba instantânea (`0 MB`) / Nova aba privada (InPrivate) |
| `Ctrl+W` / `Ctrl+Shift+T` | Fechar aba (protegida se fixada) / Reabrir última aba |
| `Ctrl+Shift+P` / Duplo clique | Fixar / Desafixar aba (Pin Tab) |
| `Ctrl+L` / `Ctrl+D` / `Ctrl+F` | Focar endereço / Favoritar / Buscar na página |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Aumentar / Diminuir / Resetar Zoom |
| `Alt+←` / `Alt+→` / `F5` | Voltar / Avançar / Recarregar |
| `Ctrl+Tab` / `Ctrl+1..9` | Alternar abas |
| `F12` | DevTools do Chromium |

---

## Flags CLI & Compilação a partir do Código

```powershell
# Compilar e testar localmente (Windows 10/11 + Rust MSVC)
git clone https://github.com/craftlab-ai/ferrum-browser.git
cd ferrum-browser
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release

# Executar com flags opcionais
.\target\release\ferrum-browser.exe --theme light
.\target\release\ferrum-browser.exe --dev-full --workspace "C:\meu-projeto"
```

---

## Licença

Distribuído sob a licença **MIT**. Veja [LICENSE](LICENSE) para mais detalhes. Parte do laboratório aberto [**CraftLab AI**](https://craftlab-ai.github.io/).
