# Verified mobile downloads

Place newly built, inspected and signed APK/IPA files here with their exact
version/build basename, for example `ecoright-0.1.0-5.apk`. Do not overwrite an old
build and call it a new version. Binary files and signing material are not source.

Follow [the build and artifact handoff guide](../docs/BUILD.md#mobile-artifact-handoff)
to inspect actual package metadata, generate SHA-256/metadata sidecars and verify
signatures independently. Upload identical bytes to the GitHub Release and the
website, then compare the downloaded hashes.

The website serves `/download/<filename>` from the deployment's download volume.
It enables a download only when `web/site/assets/releases.json` has matching
version, filename, size and checksum metadata and the file is available. Use
`scripts/stage-mobile-release.py` (or the VPS `deploy/vps_docker/release.sh
--apk ...` wrapper) instead of copying or renaming files by hand. Entries
start as `null`; update that source configuration and redeploy the website only
after inspecting the real artifacts. The root `downloads/` directory is used by
the Pi/root Compose flow; VPS Docker uses `deploy/vps_docker/downloads/` instead.

IPA distribution requires compatible Apple signing/provisioning and eligible
devices. Hosting an IPA does not make it installable on arbitrary iPhones and is
not evidence of App Store availability. See the build guide's iOS restrictions.
