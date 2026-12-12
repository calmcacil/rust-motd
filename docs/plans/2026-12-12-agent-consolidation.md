# Rust MOTD Agent Consolidation Implementation Plan

**Goal:** Build and release the login CLI, status agent and drive collector from `calmcacil/rust-motd`, with independent installation from one signed APT repository.

**Architecture:** One Cargo workspace, one release version, three executable packages and a private library for shared v1 wire types. The CLI reads a socket and a snapshot. The agent runs as the workload owner; only the separate, opt-in drive collector needs device access.

**Tech Stack:** Rust 2024, Cargo, mise, static Linux musl builds for amd64 and arm64, systemd, Podman, dpkg, APT, Ed25519 release signatures and a separate OpenPGP archive key.

---

## Scope and decisions

Source and packaging implemented; see [combined readiness](../READINESS.md) for the partial verification and release hold. Approval to consolidate source does not authorize a deployment, workflow activation, signing-key change, release, APT publication or repository archival.

| APT package | Installed command | Activation |
| --- | --- | --- |
| `rust-motd` | `/usr/bin/motd` | Existing CLI, configuration and migration behavior. No collectors installed by default. |
| `rust-motd-agent` | `/usr/bin/motd-status-agent` | Administrator explicitly selects the existing workload owner, reader group, socket and linger policy. |
| `rust-motd-drive-health` | `/usr/bin/motd-drive-health` | Administrator supplies a validated drive inventory and explicitly enables the daily timer. |

Use `Suggests: rust-motd-agent, rust-motd-drive-health` on the CLI. No dependency or version lock between these three packages. A host may run either Rust producer with the Go CLI, or the Rust CLI with either Go producer. Keep standalone distribution for all three. One version and tag simplify builds; the v1 protocols determine runtime compatibility.

## 1. Reconcile the contracts before importing code

**Inputs:** `specs/linux-parity/` in both repositories, `docs/RELEASE.md`, the agent's `INSTALL.md`, `MAINTAINERS.md` and `IMPLEMENTATION_REPORT.md`.

- [x] Record the reviewed sources: CLI `2b2a336c5fc1a787c5a1627449ffcab2a100c185`, agent `8f3bf2d2ea0992e0557c303b2c8c5aa365aa39f5`. Compare both tips again before integration. Review later commits explicitly and record the actual pre-merge CLI tip for recovery.
- [x] Resolve the agent's `ROLLOUT.md` requirement for separate tags, keys and no APT, and the CLI's ten-asset release requirement. Approve the inventory below, one Rust release trust root for the new publisher and independent APT signing. Existing standalone downloads keep their original verification rules. Never silently transfer trust from either Go project or the old Rust repository.
- [x] Review redistribution rights for both histories, including borrowed code and units. The owner approved [MIT for the consolidated project](../../specs/CONSOLIDATION.md#source-and-rights), retaining FIGlet's BSD-3-Clause notice. Check the complete imported history for private material and active automation before pushing.
- [x] Keep the CLI's existing specification URLs. Preserve the agent suite at `specs/agent/linux-parity/`. Add `specs/CONSOLIDATION.md` as the index for cross-project decisions and a migration checklist. Qualify overlapping IDs as `cli:P20`, `agent:P13`, etc. Retain both pinned Go baselines and all outstanding gates; revise distribution clauses together with their verification requirements.

**Exit:** A reviewer can identify the controlling behavior, license, signing policy and outstanding evidence for each component. Resolve conflicts before implementation.

## 2. Preserve history and establish one build

**Files:** root `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, `mise.toml`, `tools/build-arch`, `release/native-build.sh`, `README.md`, `docs/`.

- [x] Start from a clean integration branch. Import the reviewed agent commit under an unused prefix with a non-squashed subtree merge. Do not rewrite either history. Example from the CLI repository, using the reviewed SHA above:

```sh
git fetch --no-tags ../rust-motd-agent main
git subtree add --prefix=agent-import 8f3bf2d2ea0992e0557c303b2c8c5aa365aa39f5
git merge-base --is-ancestor 8f3bf2d2ea0992e0557c303b2c8c5aa365aa39f5 HEAD
```

- [x] Commit the import separately. In a mechanical move, relocate `src/` and the CLI package manifest to `motd/`, imported `status/` to `status-agent/`, `drives/` to `drive-health/`, and `contrib/` to `drive-health/contrib/`. Keep CLI samples, installers, `tools/`, `packaging/` and `release/` at the root. Preserve imported documentation and dated evidence under `docs/agent/`. Update links and path-sensitive scripts.
- [x] Create a virtual workspace with resolver 3, shared edition/version, `publish = false`, release profile and one lockfile. Keep package names `rust-motd`, `motd-status-agent`, `motd-drive-health`; preserve the CLI binary name `motd`. Merge shared dependencies deliberately. Keep the CLI's root Zig compiler settings and both `rust-lld` targets. Retire redundant manifests, tool pins and lockfiles after comparing them.
- [x] Make `mise run build`, formatting, lint and each architecture build cover the workspace. Retain `bin/motd` and add the two producer commands. Scope `--features deb` to `-p rust-motd`; stage the standalone executable before building its Debian variant. Run `mise exec -- cargo metadata --locked --no-deps --format-version 1` and inspect member names and binary targets.

**Exit:** `mise run build`, `mise run build-linux-amd64`, `mise run build-linux-arm64`, `mise run format-check`, `mise run lint` and `mise run audit` succeed. Confirm the imported SHA is still an ancestor and both original repository tips remain recoverable.

## 3. Share the protocol without coupling the services

**Files:** `protocol/Cargo.toml`, `protocol/src/{lib,status,drives}.rs`, `motd/src/status/`, `status-agent/src/{protocol.rs,http/}`, `drive-health/src/{publish,verdict}/`.

- [x] Establish a behavioral baseline after the mechanical move, before extracting types. Capture both producers' actual v1 documents and both Go and Rust clients' JSON and terminal output privately.
- [x] Move only identical wire constants, enums and document shapes into the private `protocol` crate. Keep transport, permission checks, timestamp validation, ordering, aggregation, presentation and collection logic in their current owners. Preserve strict rejection of invalid inputs, including null versus empty workloads. Keep the library free of Podman, device, HTTP client and service runtime dependencies.
- [x] Re-run the paired commands against the same sources. Verify `motd -no-config -no-color`, `motd -json`, `motd check-config -json`, `motd-status-agent version` and a direct `GET /v1/status`. Check valid empty, missing, malformed, stale and mixed results. Run `motd-drive-health` only with an isolated inventory: no arguments start a collection, not a version query.

**Exit:** Go and Rust clients independently consume each producer. A disabled or failed producer does not break login. Preserve one request, fresh observations, bounded batched inspections, the CLI helper deadlines and the single drive polling owner.

## 4. Package the optional components

**Files:** `packaging/{common,package-arch,package-deb}.sh`, new `packaging/deb/` component metadata and lifecycle scripts, `status-agent/src/install/`, `drive-health/contrib/`, `docs/INSTALL.md`.

- [x] Generalize deterministic package assembly using an explicit component allowlist. Define each package's filename, command, dependencies, files, modes, attribution and allowed lifecycle scripts. Keep `Conflicts: go-motd` specific to the CLI. Determine actual producer package collisions from file ownership; do not guess Go package names. Verify runtime tool dependencies separately on Debian stable and Ubuntu LTS.
- [x] Keep `install.sh` and `install-deb.sh` CLI-only. The agent package supplies the binary and documentation. Explicit `motd-status-agent install` generates the owner-specific system unit and tmpfiles rule. Verify `current_exe()` resolves to `/usr/bin/motd-status-agent` when installed from APT. Keep owner settings and group access outside package ownership.
- [x] Ship the drive unit and timer under the distribution's vendor unit directory. Derive the packaged unit from the reviewed standalone unit, changing only `ExecStart` from `/usr/local/bin/motd-drive-health` to `/usr/bin/motd-drive-health`. Check the effective unit, including `/etc` overrides. Preserve hardening and the daily persistent schedule. Do not ship an active inventory or start a probe on install.
- [x] Specify lifecycle ownership before adding hooks. Fresh installation leaves both services inactive. On upgrade, preserve enabled/disabled and active/inactive state; only restart an already-running package-managed agent. On removal, stop and disable only the selected package's managed service or timer. Keep operator configuration, groups, linger, inventory and last snapshot. Do not call the agent's destructive `uninstall` from package scripts. Document explicit cleanup separately.
- [ ] Before switching, inspect shell resolution, existing `/usr/local/bin` files, unit overrides and the running executable. Back up exact files, modes, config and service state. Refuse ambiguous ownership. Stop the old producer before starting its replacement; restore the old one on failure. Treat the two producers independently.

**Exit:** Inspect each `.deb` with `dpkg-deb --info` and `dpkg-deb --contents`. Verify first installation creates no surprise listener, group membership, linger change, scheduled job or device access. Rehearse migration, upgrade, downgrade and removal with actual systemd in disposable systems.

## 5. Unify release inventory and APT

**Files:** `release/{assets,stage,gates,publish,collect,indexes}.py`, `release/{sign,verify-assets,apt-index}.sh`, `release/{manifest,please}.json`, `release/workflows/*.yml.in`, `packaging/download.sh`, `motd/src/update/`, `docs/RELEASE.md`.

Exact inventory for one stable `vX.Y.Z` release:

| Signed manifest | Payloads across amd64 and arm64 | Count |
| --- | --- | ---: |
| `checksums.txt` | Existing raw `motd-linux-ARCH` binaries | 2 |
| `archive-checksums.txt` | Existing CLI archives and CLI Debian packages | 4 |
| `collector-checksums.txt` | Four standalone producer binaries, standalone service and timer, four producer Debian packages | 10 |

That is **22 assets**: 16 payloads, three manifests and three detached signatures. Keep the CLI manifests byte-compatible in format and membership: `packaging/download.sh` checks the entire four-row archive list. The collector manifest avoids a second `checksums.txt` and leaves standalone CLI updates limited to `motd`.

- [x] Define one inventory in `release/assets.py`, including per-package field and file allowlists. Derive build, signing, upload, download and completeness checks from it. Stage the two architecture-independent units once. Verify raw collector bytes against their packaged executables. Replace hard-coded asset counts and positional package selection, including `release/collect.py`'s current ten-asset check.
- [x] Move standalone collector verification into the shared release tools. Retain an explicit verifier for historical agent bundles if any exist. Update key pinning, signature checks and operator instructions. Keep signing isolated from build jobs. Verify all three manifests before publication and the relevant manifest before installing any component.
- [x] Update version preparation and `release/gates.py` for the virtual workspace, one root version, one changelog and one tag. Verify the lockfile and every package version advance together in a disposable release preparation. Update only inert workflow templates and run `mise run workflow-lint`.
- [x] Extend `release/collect.py` to authenticate both package-bearing manifests. Generalize `release/indexes.py` from `rust-motd_...` to approved package/version/architecture tuples. Require six unique packages per unified version. Check control fields, hashes and retained historical bytes. If earlier releases exist, handle their exact inventories by version. Never accept an incomplete new release as a legacy one.
- [x] Build twice from clean archives at the same source epoch with disposable trust material. Compare all deterministic assets. Rehearse missing, extra, duplicate, tampered and wrong-architecture assets, interrupted draft recovery, and refusal to overwrite different bytes. Stage and sign a new local APT tree only after verification; retain the previous complete tree on failure.

**Exit:** One authenticated APT source exposes all three packages on both architectures, with two locally signed versions available for rollback. No workflow, tag, production credential or public artifact is needed for this proof.

## 6. Prove independent installation and cutover

Run these checks in disposable native amd64 and arm64 environments. Use the existing `VERIFICATION.md` matrices for both projects. Record real commands, versions, digests, timings, separate output channels and redacted observations per architecture. Keep checks independently repeatable; missing access remains blocked.

- [x] **APT:** On Debian stable and Ubuntu LTS, authenticate the local source with a pinned `signed-by` keyring. Run `apt-cache policy rust-motd rust-motd-agent rust-motd-drive-health` and `apt-get -s install rust-motd`. Verify the CLI alone selects neither collector. Exercise all seven nonempty package combinations from clean environments, including each producer without the CLI.
- [ ] **Recovery:** Upgrade and downgrade one component while holding the others fixed. Remove each separately. Exercise Go package conflicts, unmanaged files, shadowed binaries, prior unit overrides, interrupted migration, restart failure and restoration of the exact previous binary, configuration and service state. Verify CLI Debian self-update refusal and standalone CLI-only self-update.
- [ ] **Runtime:** On both architectures exercise Go/Rust client and producer combinations, socket permissions as owner/reader/outsider, workload state changes, fresh/stale drive publications and reboot persistence. Include Alpine standalone coverage. Use authorized hardware only for physical drive observations.
- [ ] **Performance:** Compare old and unified builds on the same idle native hosts. Measure system-only terminal, JSON, full login and direct socket responses separately, with cold and warm runs. Include 8 and 28 workloads, a missing member and a multi-member pod. Confirm the 750 ms collection and one-second client budgets; investigate consistent regressions above both 20% and 10 ms. Do not use isolated agent timings as a promise about total login time.
- [x] **Documentation:** Update `README.md`, `docs/INSTALL.md`, `docs/RELEASE.md` and the agent operator guides with package selection, activation, migration, verification and rollback. Publish a combined readiness record mapping every original requirement and gate to evidence on the merged revision. Keep unresolved gates visible.

## 7. Roll out and retire the old repository

- [x] Recheck the agent repository for commits since import. Integrate any reviewed changes and repeat affected observations. Confirm both histories are reachable, all three binaries are reproducible and the source rollback point is documented. Before approval, keep the old repository usable and both repositories' automation dormant.
- [ ] After gate closure and separate authorization, activate validation first. Then authorize release preparation, signing/publication and APT deployment in their respective phases. Verify public signatures, package indexes and installation from a clean client before migrating a real host.
- [ ] Switch one component at a time on an approved host. Compare login output, service ownership, workload counts and latency before proceeding. If a switch fails, restore the saved component and state. For an archive problem, restore the prior complete signed index without changing published package bytes.
- [ ] After successful migration and rollback proof, obtain approval to add a relocation notice and archive `rust-motd-agent` read-only. Preserve history, old verification instructions and any public assets. Archiving is the final step, not a prerequisite for the merge.
