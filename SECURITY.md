# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.5.x` | Yes |
| `< 0.5.0` | Please upgrade to `0.5.x` |

## Security Architecture

- Web rendering is sandboxed inside **Chromium (Microsoft Edge WebView2)**, automatically kept up to date by Windows.
- **Dev Kit Studio** invokes the documented official `agy` CLI (for Antigravity subscriptions) or calls user-configured LLM endpoints directly over native Windows WinHTTP — with zero hidden telemetry.
- The built-in workspace file explorer strictly prevents path traversal outside the user-selected project folder.

## Reporting a Vulnerability

Please do not open public issues for exploitable vulnerabilities. Use **Report a vulnerability** (GitHub Security Advisories) in this repository with reproduction steps and estimated impact.
