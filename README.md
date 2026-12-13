# Ferrum Browser — Stealth Monochrome & Kit Dev Edition (v0.5)

Navegador desktop ultraleve baseado em **Chromium (WebView2)** com núcleo e interface gráfica **100% nativos em Rust** (`winit` + `egui` + `softbuffer` CPU 2D) e design **A3 Stealth Monochrome** com barra vertical retrátil e modos **Preto** e **Claro Branco**.

## Arquitetura, Visual & Privacidade

- **Shell CPU 2D Ultra-Leve (`egui 0.38` + `softbuffer 0.4`)**: ~`12 MB` de RAM privada na Nova Aba (sem heaps DX12/Vulkan na casca; páginas web continuam 100% aceleradas em GPU pelo Chromium WebView2).
- **Design A3 Stealth Monochrome**: Barra lateral vertical retrátil (`224px` / `48px` via `Ctrl+B`), abas numeradas (`01`, `02`, ...), relógio central, busca padrão no **Google** e índice tipográfico `01–06`.
- **Tema Claro / Preto & Fundo Configurável (`ferrum://settings`)**: Alternância instantânea entre **Preto (`#0B0C0E`)** e **Claro Branco (`#FAFAFA`)** (incluindo barra de título DWM do Windows 11), escolha da textura de fundo (**Grade 36px**, **Pontos** ou **Liso**) e atalho para definir como navegador padrão do Windows.
- **Turbo Shield Pro (6 Camadas Configuráveis em `ferrum://settings`)**:
  1. **Bloqueador de Anúncios (Rede)**: Bloqueia redes globais e brasileiras de publicidade (`Google Ads`, `DoubleClick`, `Taboola`, `Outbrain`, `MGID`, `UOL/Globo Ads`) e padrões de URL de anúncios antes de conectar.
  2. **Anti-Rastreadores & Telemetria**: Bloqueia pixels sociais (`Facebook`, `TikTok`, `LinkedIn`, `X`), `Google Analytics`, gravadores de sessão (`Hotjar`, `Clarity`, `FullStory`) e corretores de dados.
  3. **Filtro Cosmético**: Injeta CSS leve na criação do documento para ocultar caixas vazias de publicidade restantes.
  4. **Ocultar Popups de Cookies & LGPD**: Esconde avisos invasivos de consentimento (`OneTrust`, `Cookiebot`, `Didomi`) e libera a rolagem da página.
  5. **Limpar Links de Rastreamento (URLs)**: Remove parâmetros ocultos (`utm_*`, `fbclid`, `gclid`, `igshid`, `ttclid`, etc.) ao navegar ou clicar em links.
  6. **Anti-Fingerprinting + GPC / Tracking Estrito**: Ativa `COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT` nativo do Chromium, envia headers HTTP `Sec-GPC: 1` e `DNT: 1` e aplica proteção contra Canvas/Bateria/Topics API.
- **Persistência SQLite WAL (`ferrum.db`)**: Histórico com autocomplete inline na barra lateral, favoritos (`Ctrl+D`), Speed Dial editável, restauração *lazy* de sessão (`0 MB` até clicar) e preferências de tema/shield salvas.
- **Kit Dev — Antigravity Agentic Studio (`ferrum://settings` → `04 / KIT DEV & ANTIGRAVITY STUDIO`)**:
  - Layout 100% focado em fluxo agêntico estilo Antigravity (`Ctrl+Shift+D`): barra esquerda com **+ Nova Conversa** e histórico salvo no SQLite, chat editorial central com composer flutuante (`✦ Modelo`, `⚡ Turbo/Plan/Edits`, `↑`), e painel utilitário direito (`Pesquisar/URL`, `Review`, `Open File`, `Terminal`, `Browser`, `Console Web`), além do modo **Híbrido** lado a lado com o preview WebView2.
  - **Integração oficial com Assinatura Antigravity (sem API Key)** via CLI oficial `agy` (com memória multi-turno `--conversation` e seleção de modelos `Gemini 4 Hydrogen/Neon`, `Claude Sonnet/Opus 5.5`), além de suporte opcional BYOK via WinHTTP a **Gemini API**, **Ollama Local** e **OpenAI / OpenRouter**.

## Atalhos de Teclado

| Atalho | Ação |
|---|---|
| `Ctrl+B` | Recolher / Expandir barra lateral vertical |
| `Ctrl+T` | Nova aba instantânea (0 MB Chromium) |
| `Ctrl+Shift+N` | Nova aba privada (InPrivate) |
| `Ctrl+W` | Fechar aba ativa (protegida se fixada) |
| `Ctrl+Shift+T` | Reabrir última aba fechada |
| `Ctrl+Shift+P` / Duplo clique | Fixar / Desafixar aba (Pin Tab) |
| `Ctrl+L` | Focar barra de endereço (expande a lateral se recolhida) |
| `Ctrl+D` | Favoritar / Remover favorito |
| `Ctrl+F` | Buscar na página (inline) |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Aumentar / Diminuir / Resetar Zoom |
| `Ctrl+R` / `F5` | Recarregar página |
| `Alt+←` / `Alt+→` | Voltar / Avançar no histórico |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Próxima aba / Aba anterior |
| `Ctrl+1` .. `Ctrl+9` | Ir diretamente para a aba N |
| `Ctrl+Shift+D` | Abrir / Ocultar Kit Dev (Antigravity Agentic Studio) |
| `F11` | Alternar Tela Cheia sem bordas (janela inteira) |
| `F12` | Abrir DevTools do Chromium |
| `Ctrl+Shift+S` | Alternar Turbo Shield global |

## Como Compilar e Executar

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
.\target\release\ferrum-browser.exe
```
