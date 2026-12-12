# Rust MOTD Agent 1.0 - Linux parity

## Summary

An operator can replace either Go producer independently on Linux amd64 or arm64. Authorized local users get current rootless Quadlet stack status and, when enabled, the last daily drive assessment. Neither Go nor Rust MOTD needs a configuration change, runtime access or device privileges.

The [published upstream release](BASELINE.md) defines parity, including edge cases. Resolve any contradictory requirement against that release before implementation.

## Behavior

### Commands and ownership

1. **P01 - Identity.** Distribute both commands under the [unified `calmcacil/rust-motd` identity](../../CONSOLIDATION.md), with separate optional `rust-motd-agent` and `rust-motd-drive-health` packages. Preserve executable names, system unit names, paths and v1 documents. No Go runtime or Go helper is required. Other platforms, Docker, remote monitoring, historical data, notifications, filesystem capacity and self-update are outside 1.0.
2. **P02 - CLI.** `motd-status-agent` accepts `serve`, `check`, `install`, `uninstall` and `version`. Missing or unknown command prints usage to stderr and exits 2. Success exits 0; flag and operational errors explain the problem on stderr and exit 1. `version` prints `dev` or `vX.Y.Z` with a newline without host checks. `motd-drive-health` takes no arguments; unexpected arguments print usage and exit 2 before probing.
3. **P03 - Configuration.** Preserve `-config` and `-user` on all four operational commands, including double-dash and equals forms. Default to `~/.config/motd-status-agent/config.json` (target account for installation). Accept Go JSON fields `user`, `group`, `socket_path`, `linger`, ignoring additional fields. Missing or empty group and socket mean `motd-status` and `/var/run/motd-status/agent.sock`; absent linger is false. Require an absolute socket path. A nonempty configured user takes precedence for serve and uninstall; check rejects an explicit mismatch.
4. **P04 - Check.** `check` reads configuration, infers the configured user when omitted and checks that Podman and systemctl are available. Print `configuration is valid: socket=PATH group=GROUP linger=BOOL` with lowercase boolean. No service changes, live workload query or device access.
5. **P05 - Install.** Administrative `install` also accepts `-group`, `-socket` and `-linger` (default true for new installations; support `-linger=false`). Validate a real non-root owner, group, safe locations, Podman, system manager and target user manager. Explain missing prerequisites and logout implications. Preserve existing settings on upgrade. Never implicitly add readers, disable existing linger or change Podman socket permissions.
6. **P06 - Service.** Installation succeeds only with owner-readable private config, persistent runtime-directory setup and an enabled, running, queryable system `motd-status-agent.service` under the workload owner. `serve` refuses root and mismatched accounts. Logout with linger enabled and subsequent reboot preserve access. Installation never enables drive collection.
7. **P07 - Access.** Only the owner and selected group can connect by default. No network listener, token, Podman management access or client selection of account, command or discovery location. Never expose environment, arguments, runtime IDs, raw inspection output or drive identifiers in reports or journal messages.
8. **P08 - Socket lifecycle.** Refuse unowned paths, symlinks, non-sockets and active listeners. Recover only a proven stale agent socket. Concurrent starts cannot displace a live owner. On termination stop accepting requests, cancel outstanding work and remove only the socket still belonging to this instance.

### Stack status

9. **P09 - Scope.** On each request inspect the owner's direct `~/.config/containers/systemd` entries ending in `.container` or `.pod`. Exclude manual containers, `.kube`, other users and other directories. Use filename stems as stable names. A `Pod=` reference to a discovered pod, with or without `.pod`, folds that container into the pod exactly once. Unmatched references stay standalone. Include stopped and failed definitions. Ambiguous duplicate top-level names fail collection.
10. **P10 - State.** Report `running` for running members, `stopped` for clean inactivity, `failed` for confirmed failure and `unknown` for unresolved state. Aggregate required members in descending precedence `failed`, `stopped`, `unknown`, `running`. A completed successful one-shot is neutral; a failed one-shot is failed. A still-running helper participates like a regular member.
11. **P11 - Health.** Independently report the worst applicable check in order `unhealthy`, `starting`, `unknown`, `healthy`; use `none` only with no applicable check. Preserve Go's `HealthCmd` scope. An expected but unreadable result is unknown. Consumers count only `running` plus `healthy` or `none` as online. Never start, stop or repair workloads.
12. **P12 - Request.** Accept bodyless HTTP/1.1 `GET /v1/status` over the configured Unix socket, no query or transfer encoding. Reject other paths, methods, protocol versions, malformed, incomplete or over-8192-byte requests without collecting. Slow or disconnected clients cannot monopolize the service.
13. **P13 - Response.** Return 200 `application/json`, at most 1 MiB, containing integer `protocol_version: 1`, UTC RFC3339 `observed_at` at collection completion and `workloads`, sorted bytewise by unique nonblank name. Each item contains only `name`, `state`, `health`. A missing inventory directory or genuinely empty inventory yields `[]`, never null. No aggregates or cached observations. Only clients sending `X-Motd-Bandwidth: 1` may also receive monthly vnStat interface totals. Missing or invalid traffic data never invalidates workloads. Read unit state via the owner's systemd D-Bus without starting units.
14. **P14 - Failure.** Give collection 750 ms total within the client's one-second budget. Never return partial enumeration, timeout or global failure as success. A single uninspectable workload stays in a known inventory with unresolved fields unknown. Return sanitized v1 errors for failed requests. Recover automatically on the next successful request after service interruption.

### Physical drives

15. **P15 - Opt-in.** Only an administrator enables `motd-drive-health.timer`. It runs `motd-drive-health.service` as a separate root one-shot daily in local time, catching up once after missed runs. Starting the unit manually requests an immediate reading. Overlap never starts a second probe. No listener, network, login trigger or status-agent dependency. Document one polling owner per device.
16. **P16 - Inventory.** Read only `/etc/motd-drive-health/config.json`, a root-owned regular file of at most 64 KiB without group or other write access. Require one object with `drives`, 1-32 entries of `id`, `label`, `kind`. Reject unknown fields, duplicates, paths, partitions, kind mismatch and multiple aliases for a device or NVMe controller. Labels are unique, 1-32 printable ASCII bytes without edge spaces.
17. **P17 - Identity.** `id` is a whole-device basename under `/dev/disk/by-id/`: `ata-MODEL_SERIAL` for `ata`; `nvme-MODEL_SERIAL_NSID`, `nvme-eui.HEX` (16 or 32 digits) or `nvme-nguid.HEX` (32 digits) for `nvme`. Re-resolve and verify identity every run. Never substitute a numbered device, inherit a replaced drive's verdict or discover additional devices.
18. **P18 - Read only.** Read existing telemetry serially, at most ten seconds and 256 KiB per probe. Never start self-tests, change settings, enable SMART, autodetect a bridge or deliberately wake sleeping ATA drives. If standby protection cannot be established, skip ATA probing. No fallback probe.
19. **P19 - Verdict.** Only verified devices can receive a health verdict. Overall failure wins over other health evidence. Current ATA prefailure threshold breaches are warnings; historical errors alone are not. NVMe spare below threshold, reliability degradation or read-only media are failures; other recognized current warnings are advisories. Incomplete evidence never establishes healthy. Emit only these pairs:

   | State | Allowed reason |
   | --- | --- |
   | `healthy` | `passed` |
   | `warning` | `ata_prefail_now`, `nvme_advisory` |
   | `failed` | `overall_failed`, `nvme_critical` |
   | `unknown` | `missing`, `identity_mismatch`, `access_denied`, `sleeping`, `unsupported`, `timeout`, `invalid_response`, `probe_error` |

20. **P20 - Isolation.** Each configured drive gets one result even if absent, inaccessible or unsupported. Publish a complete all-unknown run as fresh and exit 0. Invalid inventory, cancellation before publication or failed write exits nonzero without refreshing the previous observation. Never reuse old rows in a new snapshot.
21. **P21 - Publication.** Readers of `/var/lib/motd-drive-health/status.json` see one complete old or new file. Require a root-owned directory and regular file, neither writable by group or others; publish mode 0644. At most 65536 UTF-8 bytes, exactly `schema_version: 1`, UTC RFC3339 completion `observed_at` ending in `Z`, and nonempty `drives` sorted bytewise by label, each exactly `label`, `state`, `reason`.
22. **P22 - Consumers.** With unchanged settings, both MOTDs can read either producer independently. A failed socket request omits containers; a valid empty response retains zero counts in JSON. Enabled drive reporting distinguishes unavailable, stale (over 36 hours) and fresh, including degraded unknowns. Reading the file never requests collection. Rendering and freshness decisions belong to the clients.

### Operations

23. **P23 - Migration.** Explicitly stage, verify and switch one producer at a time. Preserve config, group, owner, linger, socket, timer state and last complete snapshot. Never run two listeners or two polling owners. Failed cutover restores the previous working installation or stops with explicit recovery instructions. Never silently switch release publishers.
24. **P24 - Removal.** Administrative `uninstall` stops and disables the status service and removes its unit, tmpfiles rule, owned socket and selected agent config. Missing owned files are harmless. Preserve groups, memberships, linger, workloads, Podman and the independent collector. Document separate collector removal, retained inventory and snapshot, including how to disable reporting before retiring a producer.
