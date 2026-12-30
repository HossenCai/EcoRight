# EcoRight — Roadmap

The current baseline is [v0.1.0](release/v0.1.0/README.md). This roadmap is a
priority list, not a delivery schedule or a record of passed acceptance tests.
Implemented capabilities are listed in [PROJECT_STATUS.md](PROJECT_STATUS.md).

## First public release

- Review and authorize the source commit, then export clean HEAD and validate an
  independent copy without contaminating the pristine release directory.
- Rebuild Android and iOS as `0.1.0`; verify native versions, independent build
  numbers, signatures/provisioning, SHA-256 and real-device behaviour.
- Publish only verified artifacts to GitHub Release and the website; retain clear
  iOS installation restrictions and no download links for missing packages.
- Rebuild API and Web images from the same reviewed source, back up persistent
  data/configuration and verify rollback before a separately authorized VPS update.
- Complete privacy, rights and dependency review using the
  [release checklist](RELEASE_CHECKLIST.md).

## Optional store distribution

- Finish account-specific App Store Connect / Play Console setup.
- Refresh screenshots, listing and privacy/data-safety forms against the actual
  deployed data flow; the [store material](STORE_RELEASE.md) is a draft template.
- Run supported real-device/internal testing and meet the current store-account
  eligibility rules before requesting review. No store acceptance is promised.

## Operational hardening

- Retention automation and an encrypted backup/restore drill.
- Deployment monitoring, request-abuse controls and administrative audit logging.
- Native-speaker review of Malay/Tamil and accessibility/device coverage.
- Dependency maintenance and repeatable artifact provenance.

## Longer-term candidates

Indexed database storage, object storage, multi-instance coordination,
cross-device accounts, and additional jurisdictions are proposals, not current
features. Any taxonomy change must account for category enums and colour mapping
in code as well as the replaceable item rules.

Model training/fine-tuning remains outside this repository; the project provides
consented records and export interfaces, not bundled trained weights.
