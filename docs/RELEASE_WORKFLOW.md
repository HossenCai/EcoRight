# Automated release workflow

Use this flow for a normal EcoRight release after the source version has been
reviewed and committed. It keeps `.env`, `.api.env`, `data/`, `downloads/` and
the existing Docker volumes intact.

## Android build on the build machine

```bash
bash scripts/build-public.sh android --apk --api-base https://app.ecoright.net
```

The build uses the authoritative workspace version and Android `versionCode`
from `app.json`. `android-build.sh` checks the actual native metadata, embedded
JavaScript bundle and release signature, then writes the APK plus metadata and
SHA-256 sidecars under `mobile/ecoright-mobile/builds/`.

Do not rename an older package or reuse an old hash. Transfer the built APK to
the VPS, for example:

```bash
scp mobile/ecoright-mobile/builds/ecoright-0.1.0-5-*.apk \
  administrator@your-vps:/tmp/
```

## One-command VPS release

On the VPS, in the deployment checkout (`~/tmp/EcoRight` in the example):

```bash
cd ~/tmp/EcoRight/deploy/vps_docker

sudo ./release.sh --edge \
  --apk /tmp/ecoright-0.1.0-5-release-....apk \
  --age-recipient age1...
```

For a Cloudflare Tunnel deployment use `--tunnel` instead of `--edge`.
If the release only changes source or configuration and no new APK/IPA is being
published, omit `--apk`. For an IPA, also pass `--distribution ad-hoc` or
`--distribution development`; ordinary store-signed IPAs are not general website
downloads. `--artifact` is an alias for `--apk`.

`release.sh` performs these gates in order:

1. Checks workspace/Web/mobile/site versions with `scripts/project-version.py`.
2. Checks `deploy/vps_docker/.env` and `.api.env` with
   `scripts/check-deploy-config.py`: duplicate keys, malformed lines, loopback
   ports, LLM endpoint numbering, URLs and `KEY_ENV` references.
3. Runs the encrypted `backup.sh` to the supplied age public key. `--skip-backup`
   exists only for an explicitly rehearsed or already-backed-up deployment.
4. If `--apk` is present, verifies the artifact's actual version/build/package,
   copies it to `deploy/vps_docker/downloads/ecoright-<version>-<build>.apk`,
   writes sidecars and updates `web/site/assets/releases.json`.
5. Runs `deploy.sh --edge` or `--tunnel`, rebuilding both API and Web images from
   the same source and replacing the containers.
6. Runs `check.sh`, then `verify-vps-release.py` to check the backend version,
   website version, release manifest, local file size/hash and the website
   `/download/<file>` HEAD response.
7. If post-deploy verification fails, attempts `rollback.sh` using the previous
   image and leaves the persistent data/configuration untouched.

The command never prints `.api.env` values. Keep the age private key off the VPS.

## Source-only or configuration-only release

```bash
cd ~/tmp/EcoRight/deploy/vps_docker

sudo ./release.sh --tunnel \
  --age-recipient age1...
```

This still rebuilds API and Web together, backs up first and runs the same
verification.

## Manual checks and boundaries

The script automates the deployment gates, but it does not replace:

- Android signing-key custody or device testing;
- iOS archive/export, provisioning, registered-device eligibility or App Store
  review (ordinary IPA files are not universal installers);
- uploading the same verified APK/IPA bytes to a GitHub Release and comparing
  the downloaded SHA-256 with the website copy;
- real Docker build/runtime acceptance if the VPS itself cannot run the command.

For a failure before deployment, fix the reported config/artifact error and run
the same command again. For a failed post-deploy check, inspect the logs and
previous image before retrying; never remove persistent volumes to recover.
