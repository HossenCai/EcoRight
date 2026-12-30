# Upgrade a VPS from public v0.1.0 source

Primary path: [VPS Docker guide](../../../deploy/vps_docker/README.md).
For a non-Docker install, keep using the [native VPS guide](../../../deploy/vps/README.md)
and its systemd/nginx backup/rollback procedure; do not mix their runtime paths.
This is an operator procedure, not a record of a deployment performed here.

## 1. Review and back up before changing source

Use the reviewed public source from https://github.com/HossenCai/EcoRight, tag
`v0.1.0` once actually published. Do not use an arbitrary dirty checkout or
assume an image's tag proves the binary version. Plan a maintenance window and
check disk/memory; both API and Web must be rebuilt from the same source.

Keep the existing deployment's `deploy/vps_docker/.env`, `.api.env`, `data/`
and `downloads/`. `data/` contains uploads, dataset, events and saved settings.
Do not rerun installation to replace them, clear volumes, or use `down -v`,
`docker system prune --volumes`, `git clean -fdx`, or destructive rsync deletion.

From the current deployment checkout, with your own age recipient:

```bash
sudo ./deploy/vps_docker/backup.sh --age-recipient <age-public-recipient>
```

The backup briefly stops/restarts API for consistency and encrypts `.env`,
`.api.env`, `data/`, `downloads/`. Copy it off-host and verify decryption/listing
using the private key held off the VPS. Keep secrets root-readable only. Also
record source revision, Compose/nginx configuration, customized ports, Tunnel
routes and the **running** API/Web image IDs. Do not print `.api.env` to logs.

From `deploy/vps_docker` in a root Bash shell, before source/tag changes:

```bash
DC=(docker compose --env-file .env -f compose.yml)
STAMP=$(date -u +%Y%m%dT%H%M%SZ)
API_CID=$("${DC[@]}" ps -q api)
WEB_CID=$("${DC[@]}" --profile edge --profile tunnel ps -q web)
# Require both IDs for an existing Web deployment; stop if either is empty.
API_OLD=$(docker inspect -f '{{.Image}}' "$API_CID")
WEB_OLD=$(docker inspect -f '{{.Image}}' "$WEB_CID")
docker image tag "$API_OLD" "ecoright-vps-docker-api:before-$STAMP"
docker image tag "$WEB_OLD" "ecoright-vps-docker-web:before-$STAMP"
```

Record those backup tags and image IDs outside the source tree. Export images
with `docker image save` to protected off-host storage if needed. Automatic
`:rollback` only retains one prior image **under the target tag**, so changing
from an old tag to `0.1.0` may leave no automatic fallback. Explicitly saving the
running IDs is required. Retain the matching previous source/deployment files.

## 2. Update source without replacing state

Fetch/review the approved public release in a separate clean checkout; if
switching the deployment directory, copy the existing protected config and
persistent directories **once with services stopped** and verify ownership,
permissions and paths before use. Never run two API writers against the same
file dataset. Prefer replacing source in the existing deployment path while
preserving its ignored configuration/data, after backup and a reviewed diff.

Run version checks before deployment. In the existing `.env`, set
`ECORIGHT_VERSION=0.1.0` as an explicit image label, retaining all other settings.
Keep `.api.env` secrets/model/admin configuration unchanged unless deliberately
migrating. Preserve `WEB_PORT=8086`, `API_PORT=3006` and existing bind restrictions
(or deliberate reviewed overrides). VPS Docker nginx listens internally on
**8086**; its default mapping is `127.0.0.1:8086:8086`. Tunnel origin stays
**`http://web:8086`**, including Host routing for app/site/admin; protect the
admin hostname with access controls. Do not substitute port 80/8080.

## 3. Build both images, then replace containers

From the new reviewed source root, choose the deployment's existing mode:

```bash
python3 -B scripts/project-version.py check
sudo ./deploy/vps_docker/deploy.sh --edge
# OR, for the existing Cloudflare Tunnel deployment:
# sudo ./deploy/vps_docker/deploy.sh --tunnel
```

Both `--edge` and `--tunnel` build **api and web** before replacing containers.
The no-argument script builds API only and is not sufficient for this release's
Web/site changes. `--tunnel` also starts the configured cloudflared service.
Confirm final API/Web images contain license notices at
`/usr/share/licenses/ecoright/`. A static regression pass is not evidence of this
real build. Do not clean old images until acceptance and a rollback window end.

## 4. Verify the running application

```bash
sudo ./deploy/vps_docker/check.sh --edge
# Use --tunnel instead if that is the deployed mode.
curl -fsS http://127.0.0.1:3006/health
curl -fsS -H "X-Admin-Token: $ADMIN_TOKEN" \
  http://127.0.0.1:3006/api/admin/system
```

Supply the token securely from the existing operator configuration, not URL
queries or committed shell history. The backend `version` must be `0.1.0`.
Do not probe `/api/admin` as an auth check: that root route does not exist;
`/api/admin/rules` is a real protected route. Check rule source/count, saved
settings, history/image reads and consent/deletion flows using approved test data.

Open the deployed Web app and website: app version and website source-version
metadata must be `0.1.0`; check all four languages, privacy, source link and
consumer/admin isolation. Use the expected Host headers for local nginx tests,
then verify the actual HTTPS/Tunnel domains. Image tag, container health and
HTTP 200 alone do not prove application version or download package metadata.

Preserve the download volume; do not enable `0.1.0` APK/IPA links until the new
packages have been inspected, signed/provisioned, device-tested and uploaded as
the same hash-verified files as GitHub Release. See [BUILD.md](../../BUILD.md).

## 5. Explicit rollback

If acceptance fails, use the recorded running-image backup tags, not a guessed
release tag. In the deployment directory/root Bash shell:

```bash
# Replace <recorded-stamp> with the backup timestamp recorded in step 1.
docker image tag ecoright-vps-docker-api:before-<recorded-stamp> ecoright-vps-docker-api:0.1.0
docker image tag ecoright-vps-docker-web:before-<recorded-stamp> ecoright-vps-docker-web:0.1.0
docker compose --env-file .env -f compose.yml --profile edge \
  up -d --no-build --force-recreate --wait api web
# Use --profile tunnel and include cloudflared for a Tunnel deployment.
```

This assumes `.env` still selects tag `0.1.0`; adjust to the actual configured
tag if it differs. Do not call `deploy.sh` to roll back: it would rebuild images.
Restore previous Compose/nginx source/configuration if routing/config changed,
without overwriting current data. Recheck health, backend version, Web/site and
admin routing. The rolled-back runtime will report its original version even
if its local tag says `0.1.0`—another reason tags are not evidence.

Do not restore an older data backup over live writes automatically. If a data
restore is necessary, stop writers, keep a protected copy of current data,
assess compatibility/lost writes, and restore config/data consistently in the
maintenance window. Never remove the persistent volumes to fix a failed upgrade.
