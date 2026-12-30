# Security policy

## Supported versions

Security fixes are issued against the latest release tag on `main`. Older
releases are not maintained; upgrade to the newest tag before reporting.

| Version | Supported |
| --- | --- |
| 1.5.x (latest) | yes |
| < 1.5 | no |

## Reporting a vulnerability

**Please do not open a public issue.**

Email **hossen.cai@gmail.com** with:

- the affected version or commit hash;
- what an attacker can do, and the preconditions;
- reproduction steps or a proof of concept;
- whether you would like to be credited.

You will get an acknowledgement within **72 hours**. We aim to ship a fix, or a
written explanation of why the report is out of scope, within **30 days**.

Please give us a chance to fix the issue before any public disclosure. We will
credit reporters in the release notes unless you ask us not to.

## Scope

In scope:

- the Rust API (`crates/ecoright-api`) — authentication of `/api/admin/*`,
  request validation, path traversal, image handling, rate-limit gaps;
- the web apps (`web/`) — XSS, CSRF, content injection;
- the mobile app (`mobile/ecoright-mobile/`) — credential handling, insecure
  transport, data leakage between sessions;
- deployment templates (`deploy/`, `nginx.conf`, `docker-compose.yml`) —
  insecure defaults that would expose a naive self-hosted deployment.

Out of scope:

- **Classification accuracy.** A wrong bin is a bug, not a vulnerability —
  open a normal issue.
- **The hosted instance at `app.ecoright.net`.** It runs this code, but report
  operational issues to the same address rather than as a code vulnerability.
- **Self-hosted deployments that skipped the hardening steps** in
  [`docs/en/SELF_HOSTING.md`](docs/en/SELF_HOSTING.md), for example exposing the management port without network access controls.
- Denial of service through expensive classification requests. The application
  deliberately has no built-in rate limiting; put limits in your reverse proxy
  or CDN (see `docs/API.md` §Rate limiting).

## Security model, in one paragraph

The consumer surface is unauthenticated by design. A scan belongs to a session
identified by a client-supplied `X-Session-Id` (clients isolate IDs and caches by
API instance); images are only readable through
the session-scoped `/api/history/:file_id/image`, never from a public directory.
`/api/admin/*` and the Control Room are protected by `ADMIN_TOKEN`, which must be
set for startup. The explicit `ECORIGHT_INSECURE_LOCAL_ADMIN=true` development
exception is allowed only on a loopback listener. The admin HTML/CSS/JS
themselves are public; only the API is authenticated. Keep port 3006 on a
trusted network or behind an identity-aware proxy. Admin credentials are accepted
only in `X-Admin-Token`, never URL query parameters; the console fetches images
with that header and renders local Blob URLs. Consumer image URLs still contain
session capabilities: do not share them. Supplied nginx virtual hosts override
the default combined log with a query/header/referrer-free format; sensitive
image routes suppress nginx error logs because those cannot redact URI queries.
API HTTP traces record paths, not queries or headers. Apply equivalent controls
to any outer proxy/CDN and existing log archives.

The model pool is disabled in the example configuration. Enabling it authorizes
all configured endpoints to receive images/questions, including exploration and
failover. Missing referenced key variables fail startup; a rejected but nonempty
credential does not prevent its request body from being sent. Keep the pool off
for local-only/mock use, and include only trusted endpoints.
