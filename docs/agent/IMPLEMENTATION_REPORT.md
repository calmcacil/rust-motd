# Historical Rust MOTD Agent 1.0 candidate

This is the pre-consolidation record. Its release status and open checks refer to that revision. See [combined acceptance and publication](../READINESS.md) for the subsequent decision and releases.

Implementation `97a02a5982b57aa2160956e3a28c91d9630a1bc7`. Release blocked. Source of truth: [published v0.4.1](../../specs/agent/linux-parity/BASELINE.md). Observations below are from actual commands, isolated filesystems and real MOTD clients. No host services, disks, accounts or group settings were changed.

## 1.0 native lookups

The following observations supersede the original workload lookup path. On native arm64, `curl --unix-socket <socket> http://localhost/v1/status` returned the same five sorted rows as `8f3bf2d` for healthy, unchecked, starting, stopped and unhealthy workloads. The service had Podman and vnStat in its private `/usr/bin`, without systemctl. The process trace showed the user bus connection and one batched Podman inspection. Adding `-H 'X-Motd-Bandwidth: 1'` invoked `/usr/bin/vnstat --json m 2` and added only monthly data (264783508 bytes each way from a real loopback database). Both clients reported `2 of 5 online`. Without local helpers the Rust CLI rendered `0.25 GB / 0.64 GB est` in each direction. The same figures appeared with the older agent and local vnStat. Release and hardware gates remain open.

## Original build and evidence

Native Linux arm64, Rust 1.100.1. `mise run build`, `mise run format-check`, `mise run lint`, `mise run audit`, `mise exec -- shellcheck packaging/release` and `git diff --check` succeeded. Audit reported no findings across 44 locked packages. `mise exec -- cargo build --locked --workspace --release --target aarch64-unknown-linux-musl --target x86_64-unknown-linux-musl` produced four static executables. Native arm64 and QEMU x86-64 both printed `v1.0.0` for the status agent; amd64 emulation is not native sign-off.

Both published Go collectors and both Rust collectors ran in disposable Linux namespaces with no physical devices exposed. Compared nonempty workloads against released arm64 Go; compared drive snapshots on both architectures. The two MOTD clients were the upstream Go reference build and the in-progress Rust Linux build. No upstream signature trust is claimed from checksum verification alone.

## Requirements and gates

Observed means the listed behavior ran locally. Partial means additional observations are needed. Native amd64 remains required across the entire matrix.

| Gate | Requirements | Result and evidence |
| --- | --- | --- |
| V01 | P01, P02 | Partial. Both static builds ran. Arm64 missing and unknown status command and drive `--help` returned usage and exit 2; `install -h` matched Go help and exit 1. Complete native amd64 CLI capture outstanding. |
| V02 | P03, P04 | Observed arm64. `check -config` with `{}` printed `configuration is valid: socket=/var/run/motd-status/agent.sock group=motd-status linger=false`. Custom path and extra field accepted. Relative socket, mismatched user, truncated JSON and empty PATH returned 1 with the expected reason. |
| V03 | P05, P06 | Partial. Unprivileged install refused before mutation. Need disposable system manager, owner, group, linger, session bus and reboot. Installer additionally requires curl and runuser for the owner query. |
| V04 | P07, P08 | Partial. Fixed startup ENXIO by opening path-only descriptors directly. Owner query returned 200, socket/marker modes 660/600, second start refused, SIGKILL followed by restart recovered the stale pair, SIGTERM left an empty runtime directory. Reader/outsider and replacement races outstanding. |
| V05 | P09 | Partial. Pod `archive` folded its member, standalone `solo` remained, `.kube` ignored. Duplicate stem produced HTTP 500 `internal_error`. Empty-inventory discrepancy below needs review. |
| V06 | P10, P11 | Partial. In an isolated home with no user bus both Go and Rust returned the same two sorted unknown/none rows. Need live managed pods, health transitions and one-shots. |
| V07 | P12-P14 | Partial. `curl --unix-socket` observed 200 for 8192 bytes, 400 for 8193, 405 for POST, 404 for unknown path, 400 for query, body and HTTP/1.0. Pending pressure, timeout, interruption and response-size extremes. |
| V08 | P15-P17 | Partial. Rejected group-writable inventory and 0/33 entries; 32 absent drives accepted. Valid missing ATA and NVMe identifiers yielded `unknown/missing`. Need device alias, controller and identity checks on hardware. |
| V09 | P18-P20 | Blocked on authorized hardware and real reports. No awake/sleeping ATA or NVMe telemetry available. No failure was induced. |
| V10 | P15, P20, P21 | Partial. `systemd-analyze verify` passed with the collector mounted at its unit path. Units matched upstream hashes. Snapshot 0644, directory 0755, sorted rows, only observation time differed from Go. Read-only state failed before replacement; invalid inventory left prior SHA-256 `2228b12221e9d00856da14262b9728924128bea18fad05ee2374a4e720e547ee` intact. Timer catch-up, overlap and cancellation remain. |
| V11 | P13, P14, P21, P22 | Partial. Both clients consumed both producers. `motd -no-color` showed `0 of 2 online` and `degraded: Archive (unknown), Cache (unknown)`. JSON showed fresh and two missing rows. Without socket, drive output remained. Controlled freshness boundaries and full mixed-pair matrix remain. |
| V12 | P23, P24 | Blocked on authorized isolated system service migration, failed cutover, recovery and repeated removal. |
| V13 | P01, P23 | Passed locally. `packaging/release stage`, `sign`, `verify` with disposable Ed25519 key printed `Signature Verified Successfully`. Wrong key, changed unit, omitted timer, independently re-signed duplicate manifest and wrong version each exited 1. Manifest SHA-256 `63f71319f2bf9469db21463e46aaef919aa88c60f280484f6147f1edb57c363d`. |
| V14 | P01, P23, P24 | Blocked by native amd64, service and hardware evidence. Workflows absent; no tag, public release or production key. |

## Release decision

Released Go v0.4.1 returned `workloads:null` on empty enumeration. Both clients rejected that response with `container status socket exists but did not return a valid current status`. Rust emits `[]` as specified in P13. Both `check-config` calls returned `info: Config OK.` and Rust MOTD JSON contained zero counts and `0 workloads`. This intentional candidate difference requires owner confirmation before declaring parity.

Keep [rollout](../../specs/agent/linux-parity/ROLLOUT.md) paused until the blocked observations are complete. Before publication, establish an independent Rust signing key and distribute its fingerprint through a trusted channel. The disposable rehearsal key is not a release key.
