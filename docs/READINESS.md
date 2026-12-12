# Combined Linux 1.0 readiness

**Hold activation.** Source and package integration are separate from permission to publish. The [consolidation contract](../specs/CONSOLIDATION.md) records the two pre-merge commits, rights and recovery points. The original [producer observations](agent/IMPLEMENTATION_REPORT.md) and pre-merge CLI results remain historical evidence only.

## Local rehearsal, 2026-12-12

`12f96f9` and `0fc7d5f` produced equivalent v1 documents after normalizing collection times. Both Go clients and Rust reported `2 of 5 online` and the same degraded drives. Empty Rust inventory remained `[]`; a missing socket omitted the section. The merged CLI also consumed released Go producers. A read-only amd64 comparison matched both Go references on normalized JSON and terminal content.

At `e50daba`, `tools/build-arch` in opposite target orders followed by `release/sign.sh` and `release/verify-assets.sh` yielded 22 byte-identical assets, including three signatures. `release/assets.py collectors` verified the standalone subset. Missing, extra, tampered, duplicate, wrong-key and wrong-architecture inputs failed. `release/publish.py resume-local` finished a two-file draft and refused conflicting bytes. Disposable TOML version preparation advanced the workspace and four lock entries to 1.0.1. The real arm64 updater, with endpoints redirected in a private build, downloaded just the CLI manifest, signature and raw executable after lookup. Its installed bytes matched the signed 1.0.1 file.

`release/apt-index.sh` signed local indexes for both architectures and two versions. Incomplete input was rejected. On native arm64, fresh Debian 13 and Ubuntu 24.04 containers with runtime prerequisites installed accepted all seven package selections independently. `apt-get -s install rust-motd` selected only the CLI. Each package upgraded and downgraded alone. On Debian with systemd, only an active agent restarted; a disabled agent stayed inactive. A separate rootless systemd container supported the drive unit's sandbox. Removal preserved configuration, access, linger and the last snapshot. Explicit agent uninstall twice removed its configuration cleanly. No public artifact, deployment or activation occurred.

At `c3aec34` the indexer now names missing packages before scanning. After clarifying attribution, both sets of CLI packages were reassembled from the original binaries at the same epoch, re-signed and verified. All 22 files still matched between runs. The two-version indexes were regenerated and authenticated. Installation observations used the earlier copyright file.

## Evidence by gate

The rows below cover every original product ID and verification gate. “Prior” means the full row still needs a combined rerun. “Partial” means the named commands or cases ran on the combined source but do not close the entire gate. The matrices define the remaining cases; a successful build never substitutes for a native observation.

### [CLI](../specs/linux-parity/VERIFICATION.md)

| Gate | Requirements | Evidence and remaining work |
| --- | --- | --- |
| V01 | P01-P05 | Partial: report, version, system-only terminal and JSON. Repeat complete flag and channel comparisons. |
| V02 | P06-P07 | Partial: shared Go configuration, explicit and disabled sources. Repeat discovery and rejection matrix. |
| V03 | P08-P09 | Partial: Go and Rust `check-config -json` accepted the live socket. Repeat all issue cases. |
| V04 | P10-P13 | Prior: repeat wizard edits, permissions, failure recovery and Go reread. |
| V05 | P14-P19 | Partial: normalized system reports compared with both Go clients; real vnStat counters through the socket. Need duplicate logins, physical thermal zone and full terminal matrix. |
| V06 | P18-P19 | Prior: repeat reboot marker permutations. |
| V07 | P09, P20-P21 | Partial: one mixed five-state inventory, empty, absent and stopped workloads. Repeat pressure, invalid input and exact time boundaries. |
| V08 | P22-P23 | Partial: Go and Rust snapshots agreed, fresh, stale and malformed cases exercised. Repeat filesystem and clock boundaries. |
| V09 | P04-P05, P24-P27 | Partial: read-only live comparison. Need Jellyfin, active and transcoding sessions, multiple instances, proxy prefixes and remaining states. |
| V10 | P24-P27 | Prior: repeat bounded media workloads and deadlines. |
| V11 | P28-P31 | Partial: Alpine standalone, Debian mode and independent package selection. Repeat full installer and notice matrix. |
| V12 | P28-P30, P33 | Partial: arm64 package operations. Repeat Go migration and rollback on both disposable architectures. |
| V13 | P31-P33 | Partial: repeat full interruption, concurrency and recovery matrix on both architectures. |
| V14 | P28-P33 | Local release rehearsal only. Native amd64 build, installation and recovery remain required. |

### [Producers](../specs/agent/linux-parity/VERIFICATION.md)

| Gate | Requirements | Evidence and remaining work |
| --- | --- | --- |
| V01 | P01-P02 | Partial: both targets built, native agent version and arm64 usage. Repeat full CLI matrix. |
| V02 | P03-P04 | Partial: generated and custom service settings. Repeat invalid configurations. |
| V03 | P05-P06 | Partial: explicit installation in an isolated system manager, owner bus, linger, effective package path and group. Need full reboot and failure observations. |
| V04 | P07-P08 | Partial: owner and reader succeeded, outsider denied. Socket 0660, marker 0600. Repeat replacement and stale socket cases. |
| V05 | P09 | Partial: empty, standalone and stopped units. Need managed pods, ignores and duplicate discovery. |
| V06 | P10-P11 | Partial: healthy, unchecked, starting, unhealthy and stopped. Need live managed pods, helper transitions and failures. |
| V07 | P12-P14 | Partial: real `GET /v1/status` with and without traffic. Repeat framing, admission, size, deadline and disconnect cases. |
| V08 | P15-P17 | Partial: inactive install, isolated missing ATA/NVMe inventory. Need hardware identity and complete invalid cases. |
| V09 | P18-P20 | Blocked: no authorized physical device evidence. No real disks exposed to the rehearsal. |
| V10 | P15, P20-P21 | Partial: root one-shot, 0644 snapshot and explicit timer. Need missed-day, overlap and interrupted publication observations. |
| V11 | P13-P14, P21-P22 | Partial: Go and Rust clients consumed both producers, including mixed state and absent data. Repeat boundaries and all combinations on both targets. |
| V12 | P23-P24 | Partial: independent cutover, package operations and repeated uninstall. Need failure recovery and full standalone restoration. |
| V13 | P01, P23 | Local rehearsal only; repeat with approved build inputs. |
| V14 | P01, P23-P24 | Blocked by native host and hardware evidence. |

## Promotion

Before requesting validation, close both matrices and record controlled warm/cold comparisons, including 8 and 28 workloads and multi-member pods on idle native hosts. Resolve the producer redistribution grant and confirm the deliberate empty-array difference from Go v0.4.1. Follow the [release runbook](RELEASE.md) for separate build image, signing identity, App and archive approvals. Keep the old repository usable until approved migration and rollback have succeeded.
