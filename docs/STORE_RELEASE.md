# Optional App Store / Google Play submission

**Draft checklist; neither store publication nor review acceptance is claimed.**
The first public source version is [v0.1.0](release/v0.1.0/README.md). Direct
GitHub/website artifact distribution and store submission are separate steps.

- [Build guide](BUILD.md): API, Web, Android and iOS, signing and IPA restrictions.
- [Release gate](RELEASE_CHECKLIST.md): clean source and verified artifacts.
- [Listing draft](store/listing.md), [store assets](store/assets/): review against
  the actual release, current console requirements and rights before use.

## Before building

- [ ] Confirm publisher identity, bundle/package ownership, support contact and
  rights to the name/assets; availability of a name is not trademark clearance.
- [ ] Use the publisher's own Expo/EAS and Apple/Google accounts. The public app
  configuration has no pre-authorized cloud project or signing credentials.
- [ ] Use a reachable HTTPS consumer API and privacy policy. The canonical site
  is https://ecoright.net and source is https://github.com/HossenCai/EcoRight.
  Do not point mobile traffic at an Access-protected admin hostname.
- [ ] Confirm the policy names the actual operator, all enabled model providers,
  retention/deletion, backups, training consent and operational history storage.
  Model-pool failover can send images/questions to each configured provider.
- [ ] Review generated permissions, iOS privacy manifest and encryption answers
  against the exact dependencies and package; configuration is not acceptance.

## Native build and test

- [ ] Android `versionName=0.1.0`, `versionCode>=5` and greater than any previously
  distributed/uploaded code; iOS `CFBundleShortVersionString=0.1.0` and an
  independent EAS remote auto-incremented build number.
- [ ] Back up signing keys; inspect actual manifests, certificates/provisioning,
  bytes and SHA-256. JavaScript export alone does not satisfy this gate.
- [ ] Android: signed AAB for Play; APK for direct downloads. Use Play App Signing
  and check upload versus installed-app certificate differences.
- [ ] iOS: explicitly build with the production EAS profile (or a supported local
  archive/export workflow). Upload for TestFlight only with separate permission.
  A production App Store IPA is not a generic sideload installer.
- [ ] Test on supported physical devices: camera, library, denied permissions,
  weak/offline network, follow-up, history, deletion and consent withdrawal.
- [ ] Run `scripts/store-preflight.sh`; inspect warnings rather than assuming a
  fixed warning count. Passing preflight is not a native/store certification.

## Store consoles

- [ ] Review the current Apple/Google account eligibility and testing requirements.
  Closed-testing requirements depend on account type and current console rules;
  internal testing alone is not a completed closed test.
- [ ] Fill account-specific submission fields locally, never in public source.
- [ ] Create screenshots from the actual verified build and supply the console's
  current required dimensions, content/age ratings and contact details.
- [ ] Reconcile App Privacy / Data Safety with photos, random session IDs, results,
  questions, feedback, usage events, third-party model processing and retention.
  Default-off training consent does not mean no photo/history collection.
- [ ] Explain anonymous/session-based access, remote model use, backend availability
  and deletion to reviewers. Keep service/model quotas available during review.
- [ ] After explicit approval, upload and submit; record the actual outcome.

Do not invent App Store, TestFlight or Play links before those channels exist.
If offering an IPA for registered testers, disclose its signing, eligible devices,
profile expiry and installation method separately from any store claim.
