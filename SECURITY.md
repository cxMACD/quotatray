# Security Policy / 安全与隐私策略

## Our Local-First Security Guarantees

1. **Zero Cloud Telemetry**: QuotaTray has **no backend server** and sends **zero analytics or telemetry**. Network requests go exclusively from your machine to the official quota/balance endpoints of the AI providers you configure or use locally.
2. **Strictly Read-Only Discovery**: Third-party local SQLite databases and JSON state files (`Antigravity`, `Trae`, `Qoder`, `ZCode`, `WorkBuddy`, `Claude Code`, `Codex`, `cc-switch`) are opened strictly read-only and released immediately.
3. **Automatic Token Redaction**: All error strings rendered in the UI or printed via `quotatray status` are scrubbed by `redact_secrets()` (`sk-*`, JWT tokens, `Bearer` headers, and session cookies).
4. **Local Config Permissions**: User-entered tokens are stored only on your local disk at `%APPDATA%\quotatray\config.json` and are never echoed back to logs.

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.3.x` | Yes |
| `< 0.3.0` | Upgrade to `0.3.0+` |

## Reporting a Vulnerability

If you discover a security issue (for example, an unredacted credential pattern in an error path or an unsafe URL handling edge case):

- Please open a [GitHub Security Advisory](../../security/advisories/new) (private vulnerability reporting) instead of posting real tokens or exploit details in a public issue.
- Include reproduction steps and affected provider module; we aim to triage within **48 hours**.
