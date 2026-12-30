# Public source release procedure

[Website](https://ecoright.net) · [GitHub](https://github.com/HossenCai/EcoRight) ·
[First public baseline v0.1.0](release/v0.1.0/README.md).

Use [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) for the complete gate and
[BUILD.md](BUILD.md) for native builds and artifact handoff. This procedure
exports reviewed source, not runtime data, credentials or prebuilt mobile apps.

## Approval and clean HEAD

Formal export must wait for the user to review and authorize this round's source
commit. Do not create a temporary real-project commit to bypass dirty checks.
After that approved commit, the source checkout must be clean. Choose a new
absolute destination outside the checkout:

```bash
python3 -B scripts/project-version.py check
git status --porcelain  # must be empty
python3 -B scripts/export-public-source.py /absolute/path/to/EcoRight-public --release-contract
```

The exporter uses `git archive HEAD`, preserves executable scripts, safely
extracts tracked files and refuses an existing destination, dirty tree or unsafe
entries. It does not create a remote or push. Ignored files, signing keys, runtime
data and Git history must not enter the output. Do not copy a working directory
and merely delete `.git`.

With `--release-contract`, the exporter checks the extracted files before
creating the destination. It requires the CI workflow, issue templates and
pull request template under `.github/`, checks local documentation links,
and verifies version consistency against the exported workspace. These checks
run offline. Run Gitleaks, dependency audits and build tests separately.

Keep the export separate from the deployment directory. Copy the entire tree,
including hidden files such as `.github/`, when transferring it. The source
guard rejects APKs and Finder metadata (`.DS_Store`, `._*`, `__MACOSX`) even
if added after export. If initialization fails this check, remove the reported
artifacts from the publication copy or export to a new directory.

Review required source, license/notice files and release tools, run the
public-tree checker and a dedicated secret scanner against **this same tree**:

```bash
python3 -B /absolute/path/to/EcoRight-public/scripts/check-public-source.py \
  --directory /absolute/path/to/EcoRight-public
python3 -B /absolute/path/to/EcoRight-public/scripts/check-public-tree.py \
  --directory /absolute/path/to/EcoRight-public
gitleaks dir /absolute/path/to/EcoRight-public --redact
```

Also run the public-tree/re-export regression suite. Export exclusions are not a
substitute for the strict tracked-file credential scan. Confirm content/artwork
rights, third-party terms and branding separately; scanners cannot approve them.

## Validation without contaminating the release tree

Keep `EcoRight-public` pristine. Copy it to a new disposable sibling directory
and run npm, Cargo, API/Web/deployment regressions, Web packaging and Expo
exports **in that copy**. See [the release checklist](RELEASE_CHECKLIST.md) for
commands. External `CARGO_TARGET_DIR` alone is insufficient: `npm ci`, Python
imports, native generation and JS exports can still add files to their source
working directory. Use `python3 -B` and explicit output locations.

Record actual source revision, commands, dates and results. Missing toolchains,
network restrictions, failed tests, native installation, Docker builds or VPS
checks remain explicitly unverified. JS export does not certify a signed APK/IPA,
store acceptance or installation. Never copy dependencies, caches or build
outputs back to the pristine export or force-add them into its initial commit.

## First public repository initialization

Only with explicit approval, initialize the **pristine export**, not the
validation copy:

```bash
python3 -B scripts/init-public-repository.py /absolute/path/to/EcoRight-public --release-contract
git -C /absolute/path/to/EcoRight-public rev-list --count HEAD
git -C /absolute/path/to/EcoRight-public rev-list --parents -n 1 HEAD
git -C /absolute/path/to/EcoRight-public status --short
git -C /absolute/path/to/EcoRight-public remote -v
```

For this first initialization, expect one root commit without parents, only
`main`, no tags/remotes and a clean tree. This one-commit rule does not constrain
future public development. The initializer uses its explicit release identity,
local-only Git configuration and DCO `Signed-off-by`; inspect author/committer,
file list and commit text. DCO sign-off is not a cryptographic signature.

After separate approval for remote, tag and publication, from the public repo:

```bash
git remote add origin https://github.com/HossenCai/EcoRight.git
git tag -a v0.1.0 -m 'EcoRight v0.1.0'
git push -u origin main
git push origin v0.1.0
```

Never mirror, push all branches/tags, or import an unrelated repository's commit
ancestry. Publish verified binaries separately; no credentials or UDIDs belong
in release assets. Both the repository and website should link to each other.

## Dependency maintenance

Install the committed mobile lockfile with `npm ci`; do not use
`npm audit fix --force` to switch Expo SDKs. Review RustSec/npm findings on the
actual lockfiles and date of publication. Run `cargo audit --deny unsound --deny
yanked` and `npm audit` again rather than presenting a previous audit as a new
v0.1.0 result. Record unmaintained-package notices and their remediation plans;
no blanket advisory suppression is a release pass.
