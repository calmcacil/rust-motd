# Linux 1.0 implementation plan

## Context

Implement [P01-P24](PRODUCT.md) against the [released reference](BASELINE.md). The status process handles untrusted local requests as the workload user. The root collector runs without a listener. Keep these privileges separate even when one component fails or is absent.

Pinned upstream source map:

- [Commands and units](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/cmd/motd-status-agent/main.go#L32-L337), [socket and HTTP lifecycle](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/server/server.go#L22-L270), [wire errors](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/protocol/protocol.go#L61-L79).
- [Enumeration and inspection](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/discovery/quadlet.go#L33-L285), [aggregation](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/discovery/normalize.go#L25-L82).
- [Inventory and collection](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/drivehealth/collect.go#L21-L105), [probe order](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/drivehealth/probe.go#L11-L64), [identity and classification](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/drivehealth/classify.go#L30-L252), [publication](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/drivehealth/snapshot.go).

## Proposed changes

The [shared workspace](../../CONSOLIDATION.md) builds `motd-status-agent`, `motd-drive-health`, `rust-motd` and private `motd-protocol` by default. Pin stable Rust and build tools in `mise.toml`, commit the lockfile, review dependencies and build Linux x86_64 and aarch64 releases. Resolve users and groups against the host's account database. Verify this works on target hosts before choosing static linkage. No dependencies between the two packages. Share v1 wire types only.

### Status command and service (P02-P08, P23-P24)

- `status-agent/src/main.rs` dispatches typed commands. Keep parsing, account resolution and system changes distinct. Preserve upstream flag stopping rules, help output and exit channels. Normalize config defaults once. Separate install arguments from the upgrade procedure. Require root for install/uninstall and an existing access group. Never interpret a user-writable config as a privileged command or arbitrary deletion instruction.
- `status-agent/src/install/` preflights target UID, GID, absolute paths, executable ownership, runtime and user bus. Reject shared socket parents such as `/tmp` or `/run` itself. Never recursively change ownership. Write config privately (0600), unit and tmpfiles rule (0644) via same-directory replacement. Validate paths relative to trusted open directories, reject symlinks, escape systemd arguments and specifiers. Serialize mutations. Preserve prior files and activation state for rollback; report any persistent linger change.
- Reproduce `/etc/systemd/system/motd-status-agent.service`: require and order after `user@UID.service`, workload `User`, access `Group`, primary supplementary group, target HOME, runtime `/run/user/UID`, session bus, absolute `serve --config PATH --user USER`, restart on failure after 2 s, multi-user target. `/etc/tmpfiles.d/motd-status-agent.conf` creates `/run/motd-status` mode 02750 for owner/group. Apply tmpfiles, reload manager and enable/start. Verify the actual endpoint as an authorized reader. Do not generate collector config.
- `status-agent/src/socket/` binds mode 0660 with the configured group. Use restrictive creation permissions. Preserve `<socket>.owner` mode 0600 containing decimal `device:inode` without newline. Serialize stale cleanup, refuse uncertain liveness or mismatched ownership and recheck identity before unlinking. SIGINT/SIGTERM cancels work and cleans up only owned entries.

### Request path (P09-P14)

- `status-agent/src/http/` owns framing, bounded reading, client admission and encoding. Limit to 32 concurrent handlers, 2 s for headers, 3 s read/write/idle limits. Start one monotonic 750 ms deadline before discovery. Never reset it per subprocess. On disconnect, timeout or shutdown stop dispatch, terminate and reap children. Cap both command streams at 256 KiB each and drain concurrently. No shell interpolation. Keep raw stderr private.
- Serialize a validated `Snapshot` or `{protocol_version:1,error:{code,message}}` using the exact upstream messages. Handler errors: 400 `bad_request`, 403 `permission_denied`, 404 `not_found`, 405 `method_not_allowed`, 500 `internal_error` or `response_too_large`, 503 `runtime_unavailable` or overload `internal_error`, 504 `collection_timeout`. Reject oversized encoded bodies before committing headers. Malformed transport may close before a handler response.
- `status-agent/src/quadlet/` reads the inventory once. Ignore blank lines and `#`/`;` comments. In `[Container]` and `[Service]`, split at first equals, trim, last value wins. Track `Pod`, nonempty `HealthCmd`, case-insensitive `Type=oneshot`. Resolve membership after enumeration. Do not expand other systemd search paths, substitute container IDs or infer `ContainerName`. Check Podman availability even for an empty inventory.
- Inspect at most eight definitions concurrently per request. Bound total process admission across requests. Read `Unit.ActiveState` and `Service.Result` via the owner's systemd session bus for `NAME.service` or `NAME-pod.service`. `Result=failed` wins; inactive with empty/success result is stopped; active is running; otherwise unknown. A stopped successful unit satisfies its one-shots. Inspect pod children serially using the pod unit state; for a childless pod inspect its own name. Administrative lifecycle operations retain systemctl.
- For `X-Motd-Bandwidth: 1` only, run a fixed trusted `vnstat --json m 2` concurrently with collection. Project just interface IDs and monthly dates/rx/tx under `bandwidth.interfaces`. Drop optional data on errors, timeout or response overflow. Use the same request deadline, process cap and disconnect handling. Compare ordinary and extended GETs against actual user units and vnStat.
- For running/unknown units query Podman container state, exit code and health by member stem. Map created/configured/exited/stopped to stopped, running to running, others to unknown. Exited one-shots succeed on zero, fail on nonzero. Apply P10-P11; all neutral members yield running/none. Failed unit lookup retains unknown state with no applicable check per tagged normalization; failed container lookup retains unknown state and unknown health when applicable. A failed enumeration or expired deadline discards all results. Sort only after collection. Stamp UTC once.

### Daily collector (P15-P22)

- `drive-health/src/inventory/` validates the opened config descriptor without following links or blocking on special files. Limit IDs to 255 printable ASCII bytes and apply tagged grammar. Resolve whole block devices and sysfs identities before probing. Reject duplicate device numbers or controller identities as inventory errors. Keep per-device resolution failures as rows. Verify ATA encoded model/serial or NVMe namespace and serial/WWID against the selected identifier and available report fields. Fail closed on device changes.
- `drive-health/src/probe/` calls only `/usr/sbin/smartctl` with separate arguments. Check version once if an ATA probe is needed; require 7.3 or newer. Use `-j -i -H -A -d ata -n standby,3,5 DEVICE` or `-j -i -H -A -d nvme DEVICE`. ATA exit 3 means sleeping, 5 unsupported, before bitmask handling. Enforce P18 and cancel subprocesses on termination. Never pass raw JSON to logs.
- `drive-health/src/verdict/` represents allowed pairs as one enum. Command-line error means probe error; open failure distinguishes disappeared from denied. After identity verification, failed overall check or exit bit 3 wins. ATA requires available/enabled SMART, overall result and nonempty table. Match current updated prefailure attributes with positive threshold and value at or below it. Incomplete attributes or unexplained exit bit 4 cannot establish a pass. Ignore historical-only bits. NVMe requires a byte: mask `0x0d` fails, then require overall result, mask `0x72` warns, remaining unknown bits alone give probe error. Incomplete SMART command (bit 2) without overriding evidence cannot pass. Follow pinned classification for combined outcomes.
- `drive-health/src/publish/` validates all rows before writing. Use a trusted root-owned 0755 state directory and exclusive same-directory temporary file. Set 0644, sync, check cancellation, rename atomically and sync parent. Before rename clean up only this run's temporary file; report post-rename sync failure as committed with durability uncertain. Log normalized label/state/reason only.
- Ship the released unit semantics: root one-shot `/usr/local/bin/motd-drive-health` (`/usr/bin/motd-drive-health` for APT), six-minute timeout, `StateDirectory=motd-drive-health`, umask 0022, strict filesystem protection, protected homes, private network, AF_UNIX only, no new privileges. Retain required device visibility. Daily persistent timer; unit activation coalesces starts. Only the service is a supported collection entry point.

## Parallelization after approval

The integrator owns the main checkout, workspace, tools, lockfile, entry points, shared contracts and final report. First freeze command/result types, deadline cancellation, snapshot and verdict types and build both skeletons. For authorized parallel work use local branches `impl/ROLE` in sibling worktrees `../rust-motd-agent-ROLE` to isolate edits while sharing the Linux toolchain. Each owner sends its commit, blocked items and proof to the integrator. Contract changes go through the integrator before dependent work resumes.

| Role | Exclusive paths | Proof |
| --- | --- | --- |
| lifecycle | `status-agent/src/install/`, `status-agent/src/config/` | V02-V03, V12 |
| transport | `status-agent/src/socket/`, `status-agent/src/http/` | V04, V07 |
| workloads | `status-agent/src/quadlet/` | V05-V06 |
| devices | `drive-health/src/inventory/`, `drive-health/src/probe/`, `drive-health/src/verdict/` | V08-V09 |
| publication | `drive-health/src/publish/`, `drive-health/contrib/` | V10 |
| distribution | `packaging/`, `INSTALL.md`, `MAINTAINERS.md` | V13, V14 |

Merge into one review branch after contracts compile together. Serialize privileged operations on each disposable host. Integrator runs V01, V11 and cross-component gates on the merged binaries, resolves differences and submits one combined review.

## Testing and validation

Use [real-command verification](VERIFICATION.md) and [release gates](ROLLOUT.md). Record every P and V identifier against the final commit. Missing hardware, trust material or native runners is a blocked gate, never a pass.
