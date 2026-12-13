# Security Policy

## Versões Suportadas

| Versão | Suporte de Segurança |
| --- | --- |
| `0.5.x` | Suportada |
| `< 0.5.0` | Atualizar para `0.5.x` |

## Arquitetura de Segurança do Ferrum Browser

- O motor de renderização web é isolado no **Chromium (Microsoft Edge WebView2)** atualizado automaticamente pelo sistema operacional.
- O **Kit Dev Studio** utiliza a CLI oficial `agy` (para assinatura Antigravity) ou requisições diretas via WinHTTP para endpoints configurados pelo usuário, sem telemetria oculta e sem enviar dados de navegação a terceiros.
- O explorador de arquivos do workspace bloqueia *path traversal* fora do diretório selecionado pelo usuário.

## Como Reportar uma Vulnerabilidade

Não abra issues públicas para falhas de segurança exploráveis. Use o recurso **Report a vulnerability** (GitHub Security Advisories) neste repositório com passos de reprodução e impacto estimado.
