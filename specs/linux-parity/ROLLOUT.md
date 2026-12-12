# Linux 1.0.x delivery and recovery

The [stable product](../CONSOLIDATION.md) has one release stream and two trust roots. A merge into `main`, a signed GitHub release and an authenticated APT refresh are distinct events. A successful CI build alone produces only unsigned artifacts. See the [runbook](../../docs/RELEASE.md) for maintainer commands and [publication record](../../docs/READINESS.md#promotion) for observed releases.

## Protected changes

[Ruleset 29366992](https://github.com/calmcacil/rust-motd/rules/29366992) requires an up-to-date PR and the `Required` check from GitHub Actions (integration 15368) for every change to `main`. Administrators and automation have no bypass. Force pushes and deletion are blocked. Ordinary PRs have no minimum approval count. Release PRs have an additional owner approval requirement enforced by the publisher.

[CI](../../.github/workflows/ci.yml) runs on PRs targeting `main` (including title edits), main pushes, merge groups and manual dispatch, without path filters. Superseded CI runs for the same event and PR or ref can be cancelled. Publication runs are serialized separately and do not cancel in progress. Jobs start without permissions and request only what they need. Checkouts do not persist credentials. Actions use reviewed commit pins. Pull requests and native builds have no signing access.

| Job | Limit | Inputs and pass criteria |
| --- | --- | --- |
| Quality | 15 min | Pinned mise tools. Rust formatting, lint with warnings denied, locked dependency resolution, no tracked manifest/lock drift, shell syntax and lint for both installers and packaging, workflow syntax and security lint, offline Markdown links. Validate conventional PR titles from environment data only on PRs. |
| Build (linux/amd64) | 30 min | `ubuntu-24.04`, `x86_64-unknown-linux-musl`, standalone and deb modes. Check ELF machine, static linkage and package metadata. |
| Build (linux/arm64) | 30 min | `ubuntu-24.04-arm`, `aarch64-unknown-linux-musl`, identical checks. Fail fast off for the matrix. An unavailable runner is a blocker. |
| Vulnerabilities | 15 min | Audit locked Rust dependency graph and supported targets against current advisories. Fail on unavailable advisory data or unresolved vulnerabilities; any exception must be tracked, narrow and expiring. |
| Dependency review | 10 min | PR only. Inspect dependency changes for moderate or higher severity findings, including lockfile and action changes. Read-only results, no PR write token. |
| Required | 2 min | Always evaluate all preceding jobs. Only dependency review outside PRs can be skipped. Missing, failed, cancelled or unexpectedly skipped work fails the aggregate. No alternate job may reuse this name. |

[Dependabot](../../.github/dependabot.yml) groups Cargo and GitHub Actions version updates into one weekly PR assigned to `calmcacil`, Monday 05:00 Europe/Oslo, with a seven-day cooldown and one open group PR. Review action pins against repository policy. Renovate ignores this repository. Review mise tool pins manually.

## Which merges prepare a release?

[Release preparation](../../.github/workflows/release.yml) follows successful main push CI or a manual dispatch on `main`. The [gate](../../release/gates.py) checks repository, ref, exact current SHA, push run and its unique successful `Required` job. A triggering CI completion must match that run. Stale inputs stop before the App token is requested. The gate examines the **main commit message**, so the squash subject and body matter.

| Main change | Result |
| --- | --- |
| Ordinary `docs:`, `style:`, `ci:`, `chore:` or `revert:` without a breaking marker | `No release-bearing main change.` No preparation token, version PR or publisher dispatch. |
| `feat:`, `fix:`, `perf:` or `refactor:` (optional scope) | Prepare or update the single workspace version PR. Features normally advance minor; fixes, performance and refactoring advance patch. |
| `build:` (optional scope) | Prepare only for paths starting with `Cargo.`, `motd/`, `status-agent/`, `drive-health/`, `protocol/`, `packaging/`, `release/debs.py`, `tools/build-arch` or `mise.toml`. |
| Breaking subject (`!`) or `BREAKING CHANGE:` / `BREAKING-CHANGE:` line | Release-bearing regardless of the ordinary type and file filter. Review as a major change. |
| Merged release PR from the configured App | Dispatch the publisher with the merge SHA and manifest tag instead of preparing another PR. |

Before preparing a subsequent release, verify the previous manifest tag is public and remove its stale `autorelease: pending` label if present. The existing Calm Package Releaser App spans installations; mint short-lived tokens scoped to `rust-motd`. Only `release-prepare` requests PR access. [Release Please](../../release/please.json) runs in PR-only mode with type `simple`, updating [version state](../../release/manifest.json), the changelog, `$.workspace.package.version` in Cargo.toml and `$.package[?(!@.source)].version` in Cargo.lock. The latter selects all four local packages without rewriting dependency versions. The initial 1.0.0 bootstrap is complete.

## Two release decisions

1. **Approve the version PR before merge.** `calmcacil` reviews the changelog, version, lockfile and manifest and approves the exact current head. A changed head requires fresh approval. Outstanding change requests block publication. After merge the release path requires green main CI and the identical Git tree, even when the merge SHA differs from the reviewed SHA.
2. **Approve `release-sign` after both builds.** Review tag, source SHA and build summaries. This decision authorizes signing and automatic verified publication. Neither tagging nor upload requires another deployment review. `release-publish` has contents write access but no signing key.

[Publish Release](../../.github/workflows/publish-release.yml) accepts only the canonical repository and `main`, a full commit SHA and a stable `vX.Y.Z`. `RELEASE_MODE=publish` enables production. Clearing it switches automated dispatch to rehearsal and blocks production dispatch. No manual invocation substitutes for review.

| Mode | Required provenance and effect |
| --- | --- |
| `rehearse` (default) | Approved open, non-draft release PR head with green PR CI, or approved merged version with green main CI. Inspect unsigned builds in a secret-free environment. No tag, signing, upload or APT. |
| `publish` | Merged release PR in main history. Verify the current manifest and create the immutable tag once through `release-tag` if absent, then build. Only the App can create `v*` tags. |
| `recover` | Same production provenance and an existing tag pointing to the approved SHA. Resume an incomplete release. For an already public current version, both production modes verify read-only. |

Resolution checks PR author, repository, branch prefix, base and commit association. It verifies owner review timing, unchanged release public key, changelog presence, workspace membership, version inheritance and all four source-free lock entries. Reject superseded versions, mismatched tags or production manifest drift. A tag is never moved or deleted.

## Build, sign and upload

- [Native builds](../../release/native-build.sh) use the same resolved commit on both runners, check the tag for production and set `SOURCE_DATE_EPOCH` from the commit time. Verify the architecture-specific mise download, use the digest-pinned `LINUX_BUILD_IMAGE` and check pinned tool versions. Each lane produces three executables, one CLI archive and three packages. Only amd64 contributes the two standalone drive units. CI and rehearsal artifacts expire after seven days; production build and signed staging artifacts after 30 days.
- [Assembly](../../release/stage.py) selects the exact run, SHA and architecture pair, checks provenance and digests and rejects missing, mixed or unexpected files. [Inspection](../../release/assets.py) verifies static ELF architecture, package metadata, ownership, modes and contents, raw producer equality and CLI archive equality. Builds and assembly never execute staged programs with signing credentials.
- [Signing](../../release/sign.sh) uses `SIGNING_PRIVATE_KEY` only in the approved signing step with private temporary storage. Match [the release public key](../../release/public.pem), sign each manifest's exact bytes, remove the private file and independently [verify the set](../../release/verify-assets.sh). The public key's DER SHA-256 is `d832c702ba61dfc1683c595507d26512de91958aaa8ec760eccf3f8966ddb928`.
- [Upload](../../release/publish.py) rechecks the tag and signed set, creates or resumes one private draft with the matching changelog section and license, and compares any uploaded names byte for byte. Only missing files may be added. Download and verify the entire draft before making it public and latest. Confirm tag, latest API identity, public URLs, all downloads, signatures and hashes again. Record the release URL, SHA, run and digests.

## Asset inventory

**Exactly 22 public assets**, with `V` the unprefixed release and `A` one of `amd64`, `arm64`:

| Count | Name | Contract |
| --- | --- | --- |
| 2 | `motd-linux-A` | Static standalone executable, 0755. |
| 2 | `motd-V-linux-A.tar.gz` | One member named `motd-linux-A`, identical to raw. |
| 2 | `rust-motd_V-1_A.deb` | Root-owned package `rust-motd`, version `V-1`, architecture A, utils/optional. `/usr/bin/motd` built in deb mode plus copyright and `config.json.sample` under `/usr/share/doc/rust-motd/`. No maintainer hooks, config files or private material. |
| 2 | `checksums.txt`, `checksums.txt.sig` | Two raw binaries only, plus detached raw Ed25519 signature. |
| 2 | `archive-checksums.txt`, `archive-checksums.txt.sig` | Four CLI archive/package entries, plus detached raw Ed25519 signature. |
| 4 | `motd-status-agent-linux-A`, `motd-drive-health-linux-A` | Static standalone executables, identical to the corresponding package binaries. |
| 2 | `motd-drive-health.service`, `motd-drive-health.timer` | Reviewed standalone units. |
| 4 | `rust-motd-agent_V-1_A.deb`, `rust-motd-drive-health_V-1_A.deb` | Independent opt-in services. Vendor drive unit changes executable path only. |
| 2 | `collector-checksums.txt`, `collector-checksums.txt.sig` | Ten producer entries plus detached raw Ed25519 signature. |

Each manifest is ASCII, sorted by filename, one lowercase SHA-256 hex digest, two spaces, basename and LF per entry. Each signature is 64 bytes. Do not sign a re-encoded or normalized copy. The installed updater and installers must trust only this project's key. Distribute the public key and fingerprint separately in installation instructions. Verify aliases and key material match before publishing.

## Signed APT archive

`APT_MODE=refresh` enables the [APT workflow](../../.github/workflows/apt-pages.yml). After a successful `Upload`, the publisher calls it directly in the same run with `published_tag`. Monday 04:23 UTC refreshes and manual dispatches from `main` need no tag. All three paths serialize under `apt-pages`. Clearing the mode pauses refresh independently of GitHub publication.

1. **Collect.** [Check the actual run](../../release/collect.py), repository, branch, event and workflow path. A publisher invocation needs a successful `Upload` job and the supplied tag in the public stable inventory. Enumerate all public stable releases from 1.0.0, checking the exact asset set. Verify archive and collector signatures against the authorized key for each version and fetch all six packages per release. Reject duplicate or mismatched hashes, names, versions and architectures. Authenticate the previous Pages `InRelease` and both package lists; every prior filename and digest must survive. Pages is evidence of retention, never a source of package bytes.
2. **Index.** [Create a fresh multiversion tree](../../release/indexes.py) under `pool/main/r/rust-motd/` and `dists/stable/main/binary-{amd64,arm64}/`. Match every index record to its package. Publish plain `Packages` and deterministic `Packages.gz`. `Release` identifies origin and label `rust-motd`, suite and codename `stable`, component `main`, both architectures, four SHA-256 hashes, current date and 30-day validity.
3. **Sign.** Only `apt-sign` imports the OpenPGP signing subkey `B8B08855B2224F5028FFA4D0571B8CA08C687ABD` into a temporary keyring. Match the independently pinned primary fingerprint `EB306EC40095F81EBE18031BE448CD5AD14FA004`. [Sign and authenticate](../../release/apt-index.sh) clear-signed `InRelease` and detached armored `Release.gpg`, recheck all four hashes and clean up key storage. The primary secret key stays outside GitHub.
4. **Deploy.** Only `github-pages` deploys the verified artifact with Pages and identity-token write permissions. Include `.nojekyll`, public keyring and fingerprint. The [live archive](https://calmcacil.github.io/rust-motd/) serves `stable main`. [Clients](../../docs/INSTALL.md#apt-repository) pin the keyring with `signed-by`, authenticate indexes and check current and retained versions on each architecture. A successful GitHub upload alone does not establish APT availability.

## Recovery

| Failure | Response |
| --- | --- |
| Stale CI, changed release head or tree mismatch | Reconcile the PR with `main`, review the actual change and obtain green CI and any required fresh approval. Never bypass the branch rule. |
| Interrupted build or draft | Inspect the tag first. Recover the same approved SHA and inputs if tagged. Reject conflicting files or notes. Never overwrite bytes to make a rerun pass. |
| Defective public version | Restore a verified prior executable or select a retained package version explicitly. Publish corrections under a higher version. |
| APT fails after publication | The GitHub release remains public. Keep the previous complete deployment. Fix the cause and manually dispatch APT from `main`; check both signatures, hashes and client candidates. Escalate before fewer than 14 days of validity remain. |
| Key change | For planned rotation distribute bridge trust first, preserve historical Ed25519 keys at `release/keys/vX.Y.Z.pem` and update APT client keyrings independently. On compromise stop publication, revoke affected access and establish new trust out of band. |
