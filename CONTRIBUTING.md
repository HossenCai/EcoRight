# Contributing to EcoRight

Thanks for taking the time to contribute. This document covers what you need to
build the project, what we expect from a change, and how to get it merged.

## Ways to contribute

- **Bug reports** — open an issue with the template; include the version from
  `Cargo.toml` / the app's Settings screen and the exact steps to reproduce.
- **Rule data** — the classification rules in `rules/` are data, not code. Fixes
  to Singapore rules, or a rule set for another jurisdiction, are very welcome.
  Read [`rules/README.md`](rules/README.md) first; the format is strict.
- **Translations** — the app ships English, Simplified Chinese, Bahasa Melayu
  and Tamil. Translation fixes do not need an issue first.
- **Code** — see below.

## Before you start

For anything larger than a typo, open an issue first so we can agree on the
approach before you spend time on it.

## Development setup

Requirements: Rust 1.88+, Node.js 22.13+ (22.x LTS), Docker (optional, for the web stack).

```bash
git clone <your-fork>
cd EcoRight

# Backend
cp .env.example .env          # fill in an LLM endpoint; see docs/en/SELF_HOSTING.md
cargo build --workspace
cargo test --workspace

# Web apps (no build step — plain HTML/CSS/JS)
node --check web/assets/app.js
node --check web/admin/admin.js

# Mobile app
cd mobile/ecoright-mobile
npm ci
npx tsc --noEmit
cd ../..
```

Running the whole stack locally:

```bash
./start-services.sh start 127.0.0.1 8086
```

Without an API key you can still exercise the UI: point `LLM_BASE_URL` at a
local OpenAI-compatible server (Ollama, vLLM, llama.cpp), or set
`LLM_PROVIDER=mock` with `LLM_POOL_ENABLED=0` in your trusted `.env`.

## Tests and checks

Every pull request must pass CI. Core local checks include the following;
see the complete release gate in [`docs/RELEASE_CHECKLIST.md`](docs/RELEASE_CHECKLIST.md):

```bash
# Required once before the mobile-backed session regression tests.
(cd mobile/ecoright-mobile && npm ci)
python3 -B scripts/project-version.py check
cargo test --workspace --locked
node --check web/assets/app.js
node --check web/admin/admin.js
node --test scripts/test-session-isolation.mjs
node --test scripts/test-release-security.mjs
python3 -B scripts/test-vps-docker-deploy.py
python3 -B scripts/test-release-compliance.py
python3 -B scripts/test-public-source.py
python3 -B scripts/check-public-source.py
(cd mobile/ecoright-mobile && npx tsc --noEmit)
```

Before a release, also run the packaging check locally (it needs the Android
keystore, so it is not part of CI):

```bash
scripts/store-preflight.sh
```

If you change a rule file, also run:

```bash
cargo test -p ecoright-api rules
```

If you change the API, update [`docs/API.md`](docs/API.md) (and the English
summary in [`docs/en/API.md`](docs/en/API.md)) in the same pull request.

## What a good change looks like

- **Small and focused.** One concern per pull request. Refactors that are not
  required by the change belong in their own PR.
- **Tested.** New behaviour gets a test. Bug fixes get a test that fails before
  the fix.
- **No secrets, no personal data.** Never commit `.env`, API keys, keystores,
  user images or `dataset/` output. The pre-commit checklist is in
  [`docs/en/SELF_HOSTING.md`](docs/en/SELF_HOSTING.md#8-secrets).
- **No new third-party services** without discussing it first. The project is
  deliberately dependency-light and privacy-first: no analytics SDKs, no
  tracking scripts, no cookie banners.
- **Keep item policy in data.** Item-specific rules and guidance belong in the
  rule set; category enums and category-to-colour mappings remain fixed in code.
  See [`rules/README.md`](rules/README.md).

## Commit messages

Short imperative subject line, blank line, then why (not what) in the body:

```
Add per-endpoint timeouts to the LLM pool

A dead endpoint used to cost a full LLM_TIMEOUT on every request that landed
on it, which pushed the 75 s failover budget to the limit.
```

## Developer Certificate of Origin

This project uses the [DCO](https://developercertificate.org/), not a CLA.
Sign off every commit:

```bash
git commit -s -m "Fix bin label parsing for Tamil"
```

The sign-off certifies that you wrote the change, or have the right to submit
it under the project's licence (MIT OR Apache-2.0 for code, CC BY 4.0 for
content). Pull requests with unsigned commits will be asked to amend.

## Licence of contributions

By contributing you agree that:

- code contributions are licensed under **MIT OR Apache-2.0**;
- documentation and rule-data contributions are licensed under **CC BY 4.0**.

You keep your copyright; you grant the project the rights above. See
[`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE) and
[`LICENSE-CONTENT`](LICENSE-CONTENT).

## Review and merge

- A maintainer reviews within about a week. Ping the PR if it has been quiet
  for longer.
- CI must be green and the maintainer verifies DCO sign-offs.
- We squash-merge; keep your branch up to date with `main`.
- The `main` branch is the only long-lived branch. There is no develop branch.

## Reporting security issues

Do **not** open a public issue. See [`SECURITY.md`](SECURITY.md).
