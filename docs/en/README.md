# English documentation

[Website](https://ecoright.net) · [GitHub](https://github.com/HossenCai/EcoRight).
The documentation includes English guides and detailed Chinese references.
This folder is an English entry point for running and integrating the project.

| Document | What it covers |
| --- | --- |
| [Build guide](../BUILD.md) | Build API, Web, Android and iOS; verify artifacts and signing limits |
| [Automated release workflow](../RELEASE_WORKFLOW.md) | Build/stage an APK, back up, deploy VPS API+Web, verify and roll back |
| [Release checklist](../RELEASE_CHECKLIST.md) | Audited clean-source export and artifact publication gates |
| [v0.1.0 release](../release/v0.1.0/README.md) | First public source baseline and pending binary acceptance |
| [VPS upgrade](../release/v0.1.0/VPS_UPGRADE.md) | Preserve configuration/data, rebuild both Docker images and roll back |
| [Architecture](../ARCHITECTURE.md) | System overview, module boundaries, request flow, storage layout (already in English) |
| [Self-hosting](SELF_HOSTING.md) | From a clean machine to a running deployment: config, Docker, rules, reverse proxy, backups, troubleshooting |
| [macOS deployment](../../deploy/macos/README.md) | Intel / Apple Silicon Docker deployment, including Monterey 12.7.6 compatibility (Chinese) |
| [API reference](API.md) | Every endpoint, request and response shapes, error codes, admin surface |
| [Rule format](../../rules/README.md) | The markdown rule format, precedence, and how to replace the rule set (already in English) |
| [Project status](../PROJECT_STATUS.md) | What is built, what is not, known limits (already in English) |
| [Roadmap](../ROADMAP.md) | Planned work (already in English) |

Chinese originals, for reference: [`docs/API.md`](../API.md),
[`docs/DEPLOY.md`](../DEPLOY.md), [`docs/WEB.md`](../WEB.md),
[`docs/MOBILE.md`](../MOBILE.md).

## The 60-second version

- `crates/ecoright-api` — Axum service: upload, classify, history, rules,
  dataset, admin. One binary, port 3006.
- `crates/ecoright-eval` — offline evaluation CLI over a folder of test cases.
- `web/` — three static surfaces: consumer app, admin console, marketing site.
- `mobile/ecoright-mobile/` — Expo / React Native app for iOS and Android.
- `rules/` — the classification policy, as data. Nothing in the code knows what
  item-specific rule applies; category enums and colour mappings remain fixed
  in code.
- The model sees the rule set in its prompt and must answer in a fixed JSON
  shape, in English, Chinese, Malay and Tamil.

A scan is owned by a session: history and images are only readable with the
session identifier that created them. Admin access is a single bearer token.
