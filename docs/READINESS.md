# Linux 1.0.x acceptance and release evidence

**Stable and deployed.** The owner confirmed the fleet migration is complete. The [core specification](../specs/CONSOLIDATION.md) describes the deployed product. [Promotion](#promotion) records the public releases, APT verification and the subsequent workflow correction. Host details stay private.

## Historical acceptance

**Implementation accepted, 2026-12-12.** The owner accepted `18ce013` for Linux 1.0 and waived the remaining local CLI and producer checks, including controlled benchmarks. The [consolidation contract](../specs/CONSOLIDATION.md) records the two pre-merge commits, rights and recovery points. The original [producer observations](agent/IMPLEMENTATION_REPORT.md) and pre-merge CLI results remain historical evidence only.

## Local rehearsal, 2026-12-12

`12f96f9` and `0fc7d5f` produced equivalent v1 documents after normalizing collection times. Both Go clients and Rust reported `2 of 5 online` and the same degraded drives. Empty Rust inventory remained `[]`; a missing socket omitted the section. The merged CLI also consumed released Go producers. A read-only amd64 comparison matched both Go references on normalized JSON and terminal content.

At `e50daba`, `tools/build-arch` in opposite target orders followed by `release/sign.sh` and `release/verify-assets.sh` yielded 22 byte-identical assets, including three signatures. `release/assets.py collectors` verified the standalone subset. Missing, extra, tampered, duplicate, wrong-key and wrong-architecture inputs failed. `release/publish.py resume-local` finished a two-file draft and refused conflicting bytes. Disposable TOML version preparation advanced the workspace and four lock entries to 1.0.1. The real arm64 updater, with endpoints redirected in a private build, downloaded just the CLI manifest, signature and raw executable after lookup. Its installed bytes matched the signed 1.0.1 file.

`release/apt-index.sh` signed local indexes for both architectures and two versions. Incomplete input was rejected. On native arm64, fresh Debian 13 and Ubuntu 24.04 containers with runtime prerequisites installed accepted all seven package selections independently. `apt-get -s install rust-motd` selected only the CLI. Each package upgraded and downgraded alone. On Debian with systemd, only an active agent restarted; a disabled agent stayed inactive. A separate rootless systemd container supported the drive unit's sandbox. Removal preserved configuration, access, linger and the last snapshot. Explicit agent uninstall twice removed its configuration cleanly. No public artifact, deployment or activation occurred.

At `c3aec34` the indexer now names missing packages before scanning. After clarifying attribution, both sets of CLI packages were reassembled from the original binaries at the same epoch, re-signed and verified. All 22 files still matched between runs. The two-version indexes were regenerated and authenticated. Installation observations used the earlier copyright file.

## Candidate `bc640a1`, 2026-12-12

Two authorized Debian 13 migrations replaced the Go CLI with local packages and ran the Rust status agent. On arm64 a temporary rootless workload produced online, stopped and empty reports at login. On amd64 all 26 workload rows matched the old agent, both CLIs reported 26/26 online and the owner confirmed the login report. The existing drive collector still supplied the fresh snapshot. These observations cover the live CLI and status-agent switch only.

Two detached checkouts built the 1.0.0 payloads in opposite architecture orders at epoch `1797074876` on arm64. All 22 signed files matched. A resumed two-file draft matched the full set. The signed local APT snapshot had three packages per architecture. In disposable native arm64 Debian 13 and Ubuntu 24.04, switching Go to Rust and back restored the original Go executable and preserved configuration and shell resolution. A separate [same-version reinstall](INSTALL.md#apt-repository) fetched the authenticated candidate instead of retaining the local build. Alpine ran the standalone commands. No GitHub release or public APT deployment was made.

GitHub preflight found zero workflows and releases. Actions was enabled with read-only defaults, all actions allowed and no repository variables or environments. All nine action tags resolved to their pinned commits. The native staging command ran on the arm64 host with a CI-only public key. The approved image and hosted runners were verified later during promotion.

## Native amd64 package rehearsal, 2026-12-12

Rootless Debian 13 and Ubuntu 24.04 containers with runtime prerequisites installed authenticated the signed local `bc640a1` repository. All seven selections on each distribution installed exactly the requested components. Fresh installs left collectors inactive. Both distributions switched Go CLI 3.3.0-1 to Rust and back with matching original executable and config hashes. Using the separate two-version rehearsal repository, each component upgraded to 1.0.1-1 and downgraded to 1.0.0-1 independently. All three executable hashes matched after each downgrade. Removal in sequence left the other components intact. Alpine 3.24 ran the standalone CLI, agent version and drive usage commands.

In a Debian systemd container, only agent upgrades and downgrades restarted the active agent. The socket was reachable on the next one-second retry. The enabled service survived a container restart; a disabled service stayed inactive through both package changes. A failed cutover with missing configuration was recovered by restoring the saved standalone Go agent, unit, configuration and tmpfiles rule. All four hashes matched and the reader saw the original stopped workload. No physical devices were used.

## Physical drive observation, 2026-12-12

One authorized native amd64 run of the verified `bc640a1` Rust collector read the existing ATA and NVMe inventory with smartctl 7.4. A transient systemd unit mapped the output directory to private storage, verified by device and inode before collection. All configured drives passed identity and health checks. The root-owned 0644 v1 snapshot matched the last scheduled Go v0.4.1 snapshot except for `observed_at`. The live snapshot, inventory, collector and timer were unchanged. No sleeping or unhealthy drives were observed.

## Redistribution, 2026-12-12

The owner approved MIT for the consolidated project, including the producer code and systemd units. The FIGlet BSD-3-Clause notice is unchanged. All four workspace packages report MIT. Repackaging the `bc640a1` binaries for both architectures produced six Debian packages with byte-identical copies of [LICENSE](../LICENSE). Locally rendered release notes included the same text for standalone downloads.

## Evidence by gate

These tables preserve the assessment at acceptance. “Prior” means only earlier results existed. “Partial” means only the named cases ran on the combined source. “Need” and “repeat” describe gaps at that time, not pending release conditions. Unobserved local cases were waived, not passed. The waiver did not cover CI builds, signing or public distribution checks.

### [CLI](../specs/linux-parity/VERIFICATION.md)

| Gate | Requirements | Evidence and remaining work |
| --- | --- | --- |
| V01 | P01-P05 | Partial: arm64 flag, channel and positional cases against both Go clients. Need native amd64 and full standalone coverage. |
| V02 | P06-P07 | Partial: shared Go configuration, explicit and disabled sources, missing files, FIFO, null lists and invalid objects. Repeat complete discovery matrix. |
| V03 | P08-P09 | Partial: Go and Rust `check-config -json` accepted the live socket. Repeat all issue cases. |
| V04 | P10-P13 | Partial: arm64 create/edit/skip/delete, masking, mode 0600, Go reread, malformed and unwritable inputs, EOF and concurrent edit refusal. Repeat interrupted and file-only settings cases on both architectures. |
| V05 | P14-P19 | Partial: normalized system reports compared with both Go clients; real vnStat counters through the socket. Need duplicate logins, physical thermal zone and full terminal matrix. |
| V06 | P18-P19 | Passed on arm64 and amd64: absent, regular, alternate, nonregular, inaccessible and removed markers with and without `-no-config` matched upstream Go in terminal and JSON. |
| V07 | P09, P20-P21 | Partial: one mixed five-state inventory, empty, absent and stopped workloads. Repeat pressure, invalid input and exact time boundaries. |
| V08 | P22-P23 | Partial: Go and Rust snapshots agreed, fresh, stale and malformed cases exercised. Repeat filesystem and clock boundaries. |
| V09 | P04-P05, P24-P27 | Partial: read-only live comparison. Need Jellyfin, active and transcoding sessions, multiple instances, proxy prefixes and remaining states. |
| V10 | P24-P27 | Prior: repeat bounded media workloads and deadlines. |
| V11 | P28-P31 | Partial: Alpine standalone, Debian mode and independent package selection. Repeat full installer and notice matrix. |
| V12 | P28-P30, P33 | Partial: live CLI migration and disposable Debian/Ubuntu rollback on both architectures, signed arm64 reinstall. Need full helper and collision matrix. |
| V13 | P31-P33 | Partial: repeat full interruption, concurrency and recovery matrix on both architectures. |
| V14 | P28-P33 | Local signed release and disposable package selection verified on both architectures. Need approved inputs and native amd64 build. |

### [Producers](../specs/agent/linux-parity/VERIFICATION.md)

| Gate | Requirements | Evidence and remaining work |
| --- | --- | --- |
| V01 | P01-P02 | Partial: command errors, help and drive usage matched Go on both targets. Both agent versions ran natively. Need native amd64 build. |
| V02 | P03-P04 | Default, custom, unknown, relative, conflicting user, malformed and missing-tool checks matched Go on both architectures with unchanged inputs. |
| V03 | P05-P06 | Partial: isolated systemd install, user bus, linger, effective package path, group and container restart. Need logout, host reboot and missing prerequisite cases. |
| V04 | P07-P08 | Partial: owner and reader succeeded, outsider denied. Socket 0660, marker 0600, second start refused and SIGTERM cleaned up. Repeat replacement and stale socket cases. |
| V05 | P09 | Partial: empty, standalone and stopped units. Need managed pods, ignores and duplicate discovery. |
| V06 | P10-P11 | Partial: healthy, unchecked, starting, unhealthy and stopped. Need live managed pods, helper transitions and failures. |
| V07 | P12-P14 | Partial: real `GET /v1/status` with and without traffic. On arm64 rejected POST, wrong route, query, HTTP/1.0 and request body. 8192 bytes accepted, 8193 rejected, next request succeeded. Need admission, incomplete reads, response size, deadline and disconnect cases. |
| V08 | P15-P17 | Partial: inactive install, isolated missing devices and verified physical ATA/NVMe identities on amd64. Need remaining invalid inventory and identity cases. |
| V09 | P18-P20 | Partial: healthy physical ATA and NVMe verdicts matched Go. Need standby, unsupported version, timeout, all-unknown and recorded warning/failure evidence. |
| V10 | P15, P20-P21 | Partial: root one-shot, 0644 snapshot and explicit timer. Need missed-day, overlap and interrupted publication observations. |
| V11 | P13-P14, P21-P22 | Partial: Go and Rust clients consumed both producers, including mixed state and absent data. Repeat boundaries and all combinations on both targets. |
| V12 | P23-P24 | Partial: live amd64 status switch, isolated failed cutover and exact standalone agent restoration, package operations and repeated arm64 uninstall. Need drive-only and combined recovery. |
| V13 | P01, P23 | Local rehearsal only; repeat with approved build inputs. |
| V14 | P01, P23-P24 | All seven package combinations and independent version changes observed on both native architectures and distributions. Full producer recovery and hardware evidence remain open. |

## Promotion

### 1.0.0

The [initial APT deployment](https://github.com/calmcacil/rust-motd/actions/runs/48987871176) published six packages. Isolated Debian clients authenticated `stable/main` and selected `1.0.0-1` for each package. All six downloads matched the signed release. Installing the CLI alone and running `motd -v` returned `v1.0.0` on native arm64 and on amd64 via Debian multiarch and QEMU.

The [first refresh](https://github.com/calmcacil/rust-motd/actions/runs/48988765151) authenticated all six packages against the release and previous signed inventory. Both public signatures and all four index hashes verified. The validity window advanced and the package lists were byte-identical on both architectures.

Native amd64 and arm64 builds passed on PR #9, the `4184651` merge and manual dispatch. The [release workflow](https://github.com/calmcacil/rust-motd/actions/runs/48985427569) published [v1.0.0](https://github.com/calmcacil/rust-motd/releases/tag/v1.0.0) from `9984f25` after rehearsal and approval of PR #15. All 22 public assets and three signatures verified. Standalone update lookup reported 1.0.0 on native arm64 and emulated amd64.

### 1.0.1

[PR #14](https://github.com/calmcacil/rust-motd/pull/14) updated nix, Jiff, sha2 and two pinned Actions. The CLI used the updated local-date API and rendered monthly vnStat counters. [PR #16](https://github.com/calmcacil/rust-motd/pull/16) exercised protected merging. [PR #17](https://github.com/calmcacil/rust-motd/pull/17) established owner review of the exact release PR head followed by approval to sign and publish.

The owner approved [release PR #18](https://github.com/calmcacil/rust-motd/pull/18) before merge. [Publication](https://github.com/calmcacil/rust-motd/actions/runs/48992763848) released [v1.0.1](https://github.com/calmcacil/rust-motd/releases/tag/v1.0.1) from `34f147998c223895d5763fdc5c62490039137d91` on 2026-12-12. The downstream APT trigger did not fire. [Manual APT recovery](https://github.com/calmcacil/rust-motd/actions/runs/48993714213) authenticated 12 packages across both releases. Both public OpenPGP signatures, all four index hashes and the package hashes matched. Debian selected `1.0.1-1` for all three packages on both architectures and retained `1.0.0-1`.

[PR #19](https://github.com/calmcacil/rust-motd/pull/19) then replaced the missed trigger with a direct call after `Upload`. The collector was checked against the real publisher and recovery runs. The first live automatic handoff belongs to the next approved release; the 1.0.1 recovery was manual.
