# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.1.x` | Yes |
| `< 0.1` | No |

## Reporting a Vulnerability

Please report security vulnerabilities privately through GitHub Security Advisories:

https://github.com/Aureustaur/AmpBear/security/advisories/new

Do not open public issues for security vulnerabilities, exposed tokens, or credential handling flaws. Include reproduction steps, OS/version details, and impact so the report can be triaged quickly.

## Security & Privacy Guarantees

- **No telemetry:** AmpBear collects no analytics, crash reports, or usage tracking.
- **No shipped AI runtime:** All audio playback and UI logic run deterministically with zero embedded AI/ML models.
- **Streaming-only Spotify policy:** Planned Spotify integration uses OAuth PKCE and Spotify Connect Web API control only. AmpBear never downloads, decrypts, or caches encrypted Spotify audio streams.
- **Local credential hygiene:** Future OAuth token caches are stored locally outside version control. Never commit `.env`, `*.token`, `*.token.json`, or `token_cache*` files.
- **Atomic configuration writes:** `settings.toml` is written to a temporary file and atomically renamed to prevent corruption on crash or power loss.
