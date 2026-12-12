# GitHub Actions and Linux release rollout

**Recurring APT publication.** [v1.0.0](https://github.com/calmcacil/rust-motd/releases/tag/v1.0.0) is public. Both architectures verified the initial snapshot. The owner approved refresh after each publication and every Monday at 04:23 UTC. Every deployment must retain the previously signed package inventory.

The starting points are the pinned [Go workflows](https://github.com/thewildhive/go-motd/tree/a3f6e1b4f65f5879f1c575ee731880e0f828d6e5/.github/workflows), [asset builders](https://github.com/thewildhive/go-motd/tree/a3f6e1b4f65f5879f1c575ee731880e0f828d6e5/.github/scripts) and [APT maintenance guide](https://github.com/thewildhive/go-motd/blob/a3f6e1b4f65f5879f1c575ee731880e0f828d6e5/docs/APT-REPOSITORY.md#L1-L61). Retain their CI, release PR, signing, recoverable upload and APT refresh capabilities. Change the publisher, toolchain, trust roots, platform matrix and release ordering: prepare a complete draft before making it visible to updaters.

## Sequence and stop conditions

**Linux 1.0 exception:** the owner [accepted phases 1 and 1a](../../docs/READINESS.md) with the remaining local verification waived. Phase 2 must demonstrate native amd64 and arm64 compilation before phase 3. The separate approvals below still apply.

| Phase | Work and evidence required before advancing |
| --- | --- |
| 0. Specification | Markdown only. Confirm the public repository and pinned scope. Wait for explicit spec approval. |
| 1. Implementation | Write scripts as independent local commands plus inert `release/workflows/*.yml.in` templates. Lint copies in a disposable directory. Keep dependency automation dormant too. Rehearse packaging, update, restore and APT with disposable keys. Complete V01-V14 on the integrated candidate. A missing native run blocks activation. |
| 1a. Agent consolidation | Before any Actions or APT activation, complete [source and packaging consolidation](../../docs/plans/2026-12-12-agent-consolidation.md) through combined verification. Reconcile the two rollout contracts, asset inventories and trust policies. Verify the merged revision against both sets of gates. Keep workflow templates inert and APT local throughout. |
| 2. CI only | After separate authorization, check repository policy, restrict allowed actions, configure read-only defaults and enable Actions if disabled. Add **only** `ci.yml` in a focused commit. Observe a manual run, a PR and the resulting main build. Confirm exact required-check context, both runners, no secret access and predictable cancellation. |
| 3. Release preparation | After approval to provision release identities, commit public trust material, pin actions, configure protected environments and scoped app credentials. Enable `release.yml` and `publish-release.yml` in preparation-only mode. Produce a 1.0.0 release PR and a read-only rehearsal from its exact commit, without tags, uploads or production signing. Reconfirm any binary differences and V11-V14 with the release public key. |
| 4. Signed GitHub release | With explicit release approval, merge the reviewed version PR, require successful CI on the exact resulting main SHA, create the protected tag and draft, build, verify, sign and publish as described below. Require verified download, clean installation and updater lookup on both architectures before APT activation. |
| 5. APT | With separate public deployment approval, configure Pages and dedicated APT trust, add `apt-pages.yml`, manually build the initial snapshot, check both architectures from clients, then enable refresh triggers. Announce the repository only when the fingerprint and signed indexes are verified. |
| 6. Protect main | Once packages and APT are operational, require PR merges and the observed GitHub Actions `Required` check for every change to `main`, including administrator and automation changes. Block force pushes and deletion. Verify enforcement before the fleet handoff. |

Enable one phase at a time. A failure stops progression. Record the actor, approved SHA, workflow run IDs, asset hashes, public fingerprints and previous working version. A manual dispatch is not authorization to publish. Neither spec approval nor implementation completion authorizes public release or security changes.

## Common controls

- Repository guard `calmcacil/rust-motd` on all privileged jobs. Only reviewed `main` workflow code may request write credentials; no `pull_request_target`, untrusted workflow artifacts, branch-supplied shell expressions or checkout of arbitrary user input in privileged jobs. Pass event strings as data and validate them. Use clean ephemeral hosted runners, full action commit SHA pins with version comments and disabled checkout credential persistence.
- Start with no permissions, grant `contents: read` to source readers. Isolate credentials by job, environment and step. No keys for PR, dependency, build or rehearsal jobs. Protect release environments against non-main dispatch. The owner approved the shared Calm Package Releaser App; restrict each installation token to this repository. Protect `v*` tags against rewrite/deletion. Require an explicit release decision before production signing. Authorize recurring APT refresh separately from first publication.
- Pin the Rust toolchain, linkers, packaging inputs and security tools through reviewed mise/config and image digests. Cache only non-secret dependency inputs in CI; key by OS, architecture, toolchain and lock digest. Never restore untrusted caches in publishing. Keep release builds clean and use locked dependencies. Record commit, compiler, target, image, source epoch and hashes per build. Do not print private paths, command environments or secret data.
- Jobs emit actionable summaries and retain diagnostic logs without secrets. CI and rehearsal artifacts expire after 7 days; signed release staging and build metadata after 30 days. Public assets are durable. Each stage is independently invocable with a specific revision or tag. No automated test suite, test framework or test steps in CI; [runtime comparisons](VERIFICATION.md) are operator evidence. CI owns static checks, builds and artifact integrity.

## Workflow contracts

### `ci.yml` - CI

Trigger on PRs targeting `main` (including title edits), main pushes, merge groups and manual dispatch. Run without path filters. Group by PR number or event/ref, cancel superseded CI, never supersede a publishing run. No credentials beyond read access. Use Ubuntu 24.04 amd64 except native arm64 builds.

| Job | Limit | Inputs and pass criteria |
| --- | --- | --- |
| Quality | 15 min | Pinned mise tools. Rust formatting, lint with warnings denied, locked dependency resolution, no tracked manifest/lock drift, shell syntax and lint for both installers and packaging, workflow syntax and security lint, offline Markdown links. Validate conventional PR titles from environment data only on PRs. |
| Build (linux/amd64) | 30 min | `ubuntu-24.04`, `x86_64-unknown-linux-musl`, standalone and deb modes. Check ELF machine, static linkage and package metadata. |
| Build (linux/arm64) | 30 min | `ubuntu-24.04-arm`, `aarch64-unknown-linux-musl`, identical checks. Fail fast off for the matrix. An unavailable runner is a blocker. |
| Vulnerabilities | 15 min | Audit locked Rust dependency graph and supported targets against current advisories. Fail on unavailable advisory data or unresolved vulnerabilities; any exception must be tracked, narrow and expiring. |
| Dependency review | 10 min | PR only. Inspect dependency changes for moderate or higher severity findings, including lockfile and action changes. Read-only results, no PR write token. |
| Required | 2 min | Always evaluate all preceding jobs. Only dependency review outside PRs can be skipped. Missing, failed, cancelled or unexpectedly skipped work fails the aggregate. No alternate job may reuse this name. |

[Dependabot](../../.github/dependabot.yml) groups Cargo and GitHub Actions version updates in one weekly PR assigned to `calmcacil`. Renovate ignores this repository's files. Review `mise.toml` tool pins manually. Apply ordinary CI to dependency PRs. Never auto-merge trust-root, toolchain or publisher changes.

### `release.yml` - Release preparation

- Trigger on successful main CI completion or manual dispatch against `main`. Re-read the exact main SHA and its CI result; stale or untrusted event inputs stop without writing. Serialize `release-main`, no cancellation, 20-minute limit. Do not let docs-only or unrelated CI completions cut releases.
- Use a short-lived GitHub App token (`RELEASE_APP_CLIENT_ID` variable, `RELEASE_APP_PRIVATE_KEY` secret) scoped to this repository for contents, release PRs and necessary labels only. No signing keys. Use a pinned release PR generator in PR-only mode; the publishing workflow owns tag and draft creation. Maintain one open release PR with `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md` and release version state in sync. Bootstrap explicitly at `1.0.0`; never import the Go version history as Rust versions.
- Conventional changes: breaking change = major, `feat` = minor, `fix`, `perf`, `refactor` or binary-affecting `build` = patch. Documentation, style, CI and housekeeping alone do not release. Review changelog, migration notes and checksum public-key fingerprint. Verify no activation commit accidentally proposes a second bootstrap release.
- On successful CI for the merged release PR, pass the validated SHA and version to the guarded publisher by explicit dispatch. In preparation-only mode allow only rehearsal. Do not depend on a bot commit firing another workflow. Recovery dispatch must independently check merged PR provenance, current release manifest, ancestry and the required check for that SHA.

### `publish-release.yml` - Publish Release

The owner approves the exact release PR head before merge. Successful CI on the merged revision permits automatic tagging and builds. The owner then approves `release-sign` once for signing and publication. Keep tag, signing and upload jobs in separate main-only environments; only signing requires a deployment review.

Manual or app dispatch on `main` with `mode` (`rehearse`, `publish`, `recover`), exact full `sha` and stable `tag` matching `vX.Y.Z`. Default rehearsal. Reject noncanonical versions, prereleases, wrong repo or ref. Serialize production publication across all tags (`publish-stable`, no cancellation); rehearsal uses a separate SHA group. Production jobs require authorized environment access. Stop if a newer release superseded the intended latest version.

1. **Resolve (5 min, read-only).** Match SHA to approved release PR, manifest, package version and green CI. Rehearsal may use the reviewed PR SHA with its green CI, never receives production secrets and stops after unsigned artifact inspection. Publish requires merged main ancestry. Verify the existing tag peels to exactly this SHA or create it once via the restricted release identity in a separate write step. Recovery requires an existing matching tag. Never move a tag.
2. **Build (30 min each, read-only).** Check out detached verified SHA, recheck tag where applicable. Build both native matrix rows independently from the identical commit, using commit timestamp as `SOURCE_DATE_EPOCH`, UTC build date, stable order, normalized archive timestamps and root ownership. Each architecture emits three raw executables, a single-member CLI archive, three debs and provenance (amd64 also stages both standalone units once) into a uniquely named run/SHA/arch artifact. Neither lane signs. Verify the expected filename, machine, mode and package metadata before handoff.
3. **Assemble and sign (10 min, isolated `release-sign` environment).** Fetch only the exact two artifacts from this run, check content digests and commit/target metadata, reject extra files, links, duplicates, traversal, missing architecture or mixed versions. Validate extracted archive bytes against raw executable and package ownership list. Recompute all three manifests. Verify signing key corresponds to the checked-in public key. Supply `SIGNING_PRIVATE_KEY` only for signing, via private ephemeral storage, erase on exit. Sign exact manifest bytes, independently verify with public key, rehash all payloads. Do not execute staged binaries with signing credentials present.
4. **Upload (15 min, `contents: write`, no signing secrets).** Create or resume the draft for that tag and approved notes. Revalidate tag and hashes. Upload only missing assets. Download existing names and compare byte for byte; mismatch blocks publication, never clobber. Download the entire draft, verify exact inventory, all three signatures and all digests again. Only after all checks pass publish the stable release. Verify public API and download paths point to the same tag. Recovery of an already published release is read-only verification, never mutation. No writes to main.
5. **Handoff.** Record release URL, SHA, file digests and successful verification. APT refresh can proceed only for a confirmed complete public stable release. Rehearsal and failed jobs cannot trigger a release-specific deployment. Public release lookup, `-v`, installation, update and rollback results are recorded by operators outside the workflow.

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

### `apt-pages.yml` - Publish APT Repository

- `Publish Release` calls `apt-pages.yml` directly after a successful `Upload` and passes the published tag. Fail the run if the tag is missing from the public stable inventory. Keep manual dispatch from `main` and the Monday 04:23 UTC schedule (`23 4 * * 1`). Revalidate repository, source workflow, event and public release independently; never run code or consume uploaded build artifacts from a triggering branch. Serialize `apt-pages`, no cancellation. Rebuild from all stable releases every time, so one refresh can safely cover several releases.
- **Collect (30 min, contents read).** From trusted main enumerate every page of non-draft, non-prerelease `vX.Y.Z` releases from 1.0.0. For each verify the exact archive and collector manifest signatures against its authorized release key, unique package SHA-256 and package name, version and architecture for both targets. Require all six packages per version and at least one version. Compare retained inventory with the prior known-good list, refuse omissions. Do not source packages from old Pages content.
- **Index and sign (15 min, `apt-sign`).** Build a fresh tree `pool/main/r/rust-motd/` and `dists/stable/main/binary-{amd64,arm64}/Packages` plus deterministic `Packages.gz`, all versions included. `Release` uses Origin and Label `rust-motd`, Suite and Codename `stable`, Components `main`, both architectures, hashes, current Date and Valid-Until 30 days later. Import a separate OpenPGP `APT_SIGNING_KEY` into a private temporary home, match the independently recorded uppercase 40-hex `APT_SIGNING_FINGERPRINT`. Generate clear-signed `InRelease` and detached armored `Release.gpg`. Verify both signatures with the public key and recheck all index hashes. Clean private material even on failure.
- **Deploy (10 min).** Upload only the verified public tree, `.nojekyll`, `rust-motd-archive-keyring.gpg` and `signing-key-fingerprint.txt`. A separate `github-pages` environment job alone gets `pages: write` and `id-token: write`. Deploy one complete artifact to the planned `https://calmcacil.github.io/rust-motd/` endpoint. No site files written to main. Preserve last working deployment if build/sign fails.
- **Operator verification.** Publish independently verified fingerprint and `Signed-By` instructions for `stable main` using `/etc/apt/keyrings/rust-motd-archive-keyring.gpg`. Confirm an authenticated index refresh, `apt-cache policy rust-motd`, explicit older version selection when available and latest install on each architecture. On propagation mismatch retry after convergence, never disable authentication.

## Failure and recovery

| Failure | Operator action |
| --- | --- |
| CI or rollout regression | Stop at the affected phase. Inspect job summary and rerun just the failed checks at the same SHA. Fix via reviewed commit. Before disabling a required job coordinate its rule removal to avoid locking the branch. Keep publishing independently pausable. |
| Failed build, signing or partial draft | Retain draft and provenance. Recover the same tag and exact approved run inputs. Reuse verified staged bytes or rebuild with identical inputs and compare. Never overwrite differing assets; if unrecoverable abandon that version and cut a corrected version. |
| Bad public release | Halt promotion, document affected hashes, point operators to a previously verified binary or explicit package version and ship a higher corrective patch. Never rewrite history, tags, published bytes or downgrade clients silently. |
| APT refresh failure | Preserve previous complete deployment. Inspect weekly run history and remaining validity; escalate before fewer than 14 days remain. Repair and manually rebuild from signed releases. Track schedule inactivity, key expiry and hosting capacity; retain historic packages for rollback. |
| Key rotation or compromise | Keep encrypted backups and revocation material outside GitHub. For planned release rotation distribute a bridge version trusting the new key before switching, keep per-version historic public keys. For APT change update fingerprint and client keyrings through an authenticated channel. On compromise stop publishing, revoke access and affected keys, establish new trust out of band, then reauthorize. Never weaken verification to recover. |

No workflow should require a personal access token, user machine, private server or live media credentials. The production signing keys, app IDs and APT fingerprint are owner-provisioned rollout inputs, deliberately absent from this spec.
