# EcoRight — Project status

Public source baseline: **v0.1.0**. [Website](https://ecoright.net) ·
[GitHub](https://github.com/HossenCai/EcoRight).

## Present in the source

- Rust/Axum API: photo classification, questions, rules, session-scoped history,
  feedback, conversations, consent-gated training records and dataset export.
- Consumer Web app, separate admin UI and four-language website. Admin APIs
  require `X-Admin-Token`; static admin files are not a server-side login gate.
- Expo/React Native Android and iOS clients: camera/library, results, history,
  insights, settings and opt-in training consent.
- OpenAI-compatible vision endpoints, optional multi-endpoint model pool and a
  deterministic mock provider. No model weights are distributed.
- Editable item rules and guidance, append-only file storage, offline evaluation
  CLI, deployment templates and source/build validation tools.

This lists source capabilities, not newly certified build or production results.

## Release status

The source baseline does **not** establish that a v0.1.0 binary has been built,
signed, installed or uploaded. Android and iOS packages must be rebuilt as
`0.1.0`, checked against their actual native metadata, and tested on devices
before GitHub Release and website downloads are enabled. App Store and Google
Play publication has not been completed. JavaScript export is not APK/IPA
validation; static deployment tests are not a real Docker/VPS acceptance test.

Use [BUILD.md](BUILD.md), [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) and the
[v0.1.0 notes](release/v0.1.0/README.md). Record each check's command, source
revision, date and outcome for this release; no earlier build evidence is reused.

## Known limits

- Classification needs a reachable API and vision model; output may be wrong.
  Check local waste-authority guidance. Item rules are replaceable data, while
  category enums and category-to-colour mappings remain fixed in code.
- No accounts or cross-device synchronization. A random session ID is an access
  credential: losing it loses access to old scans; leaking it grants access.
- Training consent does not disable operational image/history storage. Deletion
  removes the scan and linked records; operators must define retention/backups.
- File writes are coordinated within one process; multi-instance deployment needs
  additional storage/locking design.
- Provider quotas, latency and translation quality require target-environment
  testing. Native signing, installation, store review and public endpoint
  availability require separate acceptance.
- IPA installation is limited by Apple signing/provisioning and distribution
  method; a normal IPA cannot be installed on arbitrary iPhones.

## Next decisions

Review content/asset rights, current dependency advisories, production privacy
information, signing-key backups and download metadata before publication.
Priorities beyond that are in [ROADMAP.md](ROADMAP.md).
