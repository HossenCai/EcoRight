# EcoRight v0.1.0 — first public source baseline

[Website](https://ecoright.net) · [GitHub](https://github.com/HossenCai/EcoRight)

This version establishes the public starting point for the API, Web, Android
and iOS source. It is not a statement that new signed packages, production
images or store submissions have already been produced or accepted.

## Included

- Rust/Axum API with photo classification, session-scoped history/images,
  feedback, conversations and consent-gated training-record export.
- Four-language consumer Web/mobile clients, separate admin console and website.
- Replaceable item rules/guidance, OpenAI-compatible vision endpoints, optional
  model pool, mock provider, file persistence and offline evaluation CLI.
- Build/version checks, clean source export tooling and deployment templates.

## Build and publication status

Android and iOS must be rebuilt with user-visible version **0.1.0**, then inspected,
signed/provisioned appropriately and tested. Android local code starts at **5**;
if a higher code was distributed, choose a higher one. iOS retains the EAS remote
build-number sequence and auto-increment; no remote build number is asserted here.

No v0.1.0 APK/IPA size, SHA-256, native installation result, Docker build result or
online acceptance is supplied by these notes. Record those from the actual new
artifacts. Do not relabel existing packages. JavaScript export is not an IPA.
Ordinary IPA downloads are limited by Apple signing/provisioning and do not
support arbitrary iPhone installation. Neither App Store nor Play availability
is claimed; keep download entries disabled until verified artifacts exist.

## Limits and licensing

Classification depends on a reachable vision service and can be wrong. Item
rules are editable data, but categories/colours remain fixed in code. There are
no user accounts or cross-device history; session IDs are credentials. Storage
is single-process file-based. Training consent does not disable operational
history retention. Review the [status](../../PROJECT_STATUS.md) for limits.

Code is **MIT OR Apache-2.0**, at your choice. Documentation, rule data, site/store
copy and artwork are **CC BY 4.0**; brand/trademark use is independent. Third-party
components retain their own terms; no model weights or third-party service rights
are granted. See [license boundaries](../../../README.md#license),
[trademarks](../../../TRADEMARKS.md) and
[third-party notices](../../../THIRD_PARTY_NOTICES.md).

## Operator guides

- [Build API, Web, Android and iOS](../../BUILD.md)
- [Release and artifact checklist](../../RELEASE_CHECKLIST.md)
- [Audited clean source export](../../OPEN_SOURCE_RELEASE.md)
- [Preserving VPS Docker data/configuration during upgrade](VPS_UPGRADE.md)

Source review, commit, formal export, public initialization, tagging, push,
artifact upload and deployment each require explicit approval. This preparation
round performs none of the native signing, deployment or publication steps.
