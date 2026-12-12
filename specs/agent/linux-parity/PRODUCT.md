# Local MOTD producers: Linux 1.0.x contract

The two optional producers let ordinary login users see rootless Podman workloads and daily drive health. The agent provides a live response. The collector publishes the last complete observation. Neither requires giving readers a Podman socket, device access or an administrator account.

The [unified project](../../CONSOLIDATION.md) ships both independently. This document owns `agent:P01-P24`; [CLI P20-P23](../../linux-parity/PRODUCT.md#local-observations) define the report a user sees.

## Commands and access

1. **P01 - Distribution.** `rust-motd-agent` provides `motd-status-agent`; `rust-motd-drive-health` provides `motd-drive-health`. Both are native Linux amd64 and arm64 programs. Neither requires Go, the CLI or the other producer. Keep existing paths, command and unit names and v1 documents across upgrades. Neither producer self-updates, monitors remote machines, sends alerts or maintains a history.
2. **P02 - Invocation.** `motd-status-agent` accepts `serve`, `check`, `install`, `uninstall` and `version`. No command or an unknown one writes usage to stderr and exits 2. Operational or flag errors (including subcommand help) use stderr and exit 1. Success exits 0. `version` prints `dev` for a debug build or `vX.Y.Z` for a release, with LF and no host check. `motd-drive-health` takes no arguments, including no version flag; unexpected arguments produce usage and exit 2 before any probe.
3. **P03 - Agent settings.** All operational commands accept `-config` and `-user`, including double hyphens and `=value`. Parsing stops at a positional argument, `-` or `--`. The normal file is `~/.config/motd-status-agent/config.json`, in the target home for installation. `serve` and `check` read `user`, `group`, `socket_path` and `linger` case-insensitively, ignore extra fields and default nulls. Empty group or socket means `motd-status` or `/var/run/motd-status/agent.sock`. Require an absolute socket. Absent linger in a file is false. A nonempty configured owner takes precedence for serving and removal; removal must also match the installed owner.
4. **P04 - Preflight.** `check` accepts the configured user when omitted, rejects conflicting explicit and configured users and requires executable `podman` and `systemctl`. It prints `configuration is valid: socket=PATH group=GROUP linger=BOOL` with lowercase boolean. It does not query live workloads, start services or inspect drives. Use the CLI checker to verify a live endpoint.
5. **P05 - Enrollment.** Run `install` as root with an existing non-root workload owner and access group. It additionally accepts `-group`, `-socket` and `-linger` (default true). `-linger=false` leaves existing linger alone; without linger, logout may stop the user manager. Enabling linger can persist even if installation fails. Validate executable, locations, manager, bus and prerequisites. Reject conflicting existing settings. Never add readers, grant runtime management access or change Podman socket permissions.
6. **P06 - Service.** A successful install leaves private owner-readable settings, a runtime directory rule, and an enabled, running `motd-status-agent.service` with a queryable socket. This is a system service running as the workload owner, using that account's user manager. `serve` rejects root, mismatched owner or mismatched effective UID. Use linger and persistent directory provisioning for service availability across logout and reboot. Drive collection remains independent.
7. **P07 - Readers.** Connection authority comes from the local socket and parent directory. Default access is for the owner and selected group. No TCP listener, token, request-specified account, command or discovery path. Return logical names and normalized states, never runtime IDs, arguments, environment, raw inspection output or drive identifiers.
8. **P08 - Lifecycle.** Refuse symlinks, unexpected entries, active listeners and uncertain ownership. Only a proven stale socket of this service may be reclaimed. Concurrent starts must not displace the listener. Shutdown stops acceptance, cancels pending work and removes only owned entries still belonging to the instance.

## Workload status

9. **P09 - Scope.** Each request reads the owner's direct `~/.config/containers/systemd` entries ending in `.pod` or `.container`. The filename stem names the workload. Fold a container with `Pod=NAME` or `Pod=NAME.pod` into the matching discovered pod once. An unmatched reference stays standalone. A childless pod counts as one workload. Include inactive and failed definitions. Reject ambiguous top-level names. Exclude manual containers, `.kube`, other accounts and other search paths.
10. **P10 - State.** From strongest to weakest, a required member contributes `failed`, `stopped`, `unknown` or `running`. The strongest wins across the workload. A successful completed one-shot is neutral, a failed one counts as failed and a running one participates normally. With only neutral members the result is `running` with health `none`.
11. **P11 - Health.** Independently take the worst applicable health: `unhealthy`, `starting`, `unknown`, `healthy`. A nonempty `HealthCmd` identifies a checked member. An unreadable expected check is unknown; no applicable check gives `none`. Only `running` with `healthy` or `none` counts as online. Never start, stop or repair workloads to report them.
12. **P12 - Request.** One bodyless HTTP/1.1 `GET /v1/status` with a valid `Host` per Unix connection. No query, transfer encoding, pipelining or request body. Reject other methods, paths and versions. The complete request header limit is 8192 bytes. Slow, excessive and disconnected clients must not hold collection resources indefinitely.
13. **P13 - Response.** Success is HTTP 200 `application/json` at most 1 MiB. Return integer `protocol_version:1`, UTC RFC3339 `observed_at` at completion and `workloads`, sorted bytewise by unique nonblank name. Each row has exactly `name`, `state`, `health`. A missing or empty inventory with the runtime available yields `[]`, never null. No cached observations or supplied aggregates. Only `X-Motd-Bandwidth: 1` opts into optional `bandwidth.interfaces` monthly vnStat totals. Omit unusable traffic without losing workload results.

    ```json
    {
      "protocol_version": 1,
      "observed_at": "2026-12-12T12:00:00Z",
      "workloads": [{"name": "library", "state": "running", "health": "healthy"}]
    }
    ```

14. **P14 - Failure.** Collection has one 750 ms budget inside the CLI's one-second request. An unresolved member need not hide other known workloads. Incomplete enumeration, unavailable runtime or timeout cannot masquerade as an empty or successful partial response. Report sanitized errors where the connection permits. The next request starts fresh.

## Drive health

15. **P15 - Activation.** Only an administrator opts into `motd-drive-health.timer`. It schedules the root one-shot `motd-drive-health.service` daily in local time with persistent catch-up. Starting the service requests an immediate reading; repeated starts of the same active unit coalesce. Use the unit as the only collection entry point. One polling owner per device. No listener, network requirement, login trigger or agent dependency.
16. **P16 - Inventory.** `/etc/motd-drive-health/config.json` is a root-owned regular file, no group/other write access, at most 65536 bytes. Its only key is `drives`: 1-32 objects containing only `id`, `label`, `kind`. Labels are unique, 1-32 printable ASCII bytes without edge spaces. Reject unknown fields, duplicate IDs, paths, partitions, incompatible ID forms and duplicate resolved devices or NVMe controllers.
17. **P17 - Identity.** Use a whole-device basename under `/dev/disk/by-id/`. `ata` uses `ata-MODEL_SERIAL`. `nvme` uses `nvme-MODEL_SERIAL_NSID`, `nvme-eui.HEX` (16 or 32 hex digits) or `nvme-nguid.HEX` (32 digits). Resolve and verify every run. Never substitute a numbered device, discover extra devices or transfer a previous verdict to a replacement.
18. **P18 - Observation.** Read existing telemetry serially, up to ten seconds and 256 KiB per probe. Never start self-tests, change device settings, enable SMART, autodetect a bridge or deliberately wake sleeping ATA drives. Skip ATA probes without confirmed standby protection. No fallback probe.
19. **P19 - Verdict.** Verify identity before assigning health. Overall failure takes precedence. A current ATA prefailure threshold breach warns; historical events alone do not. NVMe spare below threshold, reliability degradation or read-only media fail; other recognized current warnings are advisories. Incomplete evidence cannot establish health. Only these pairs are legal:

    | State | Reasons |
    | --- | --- |
    | `healthy` | `passed` |
    | `warning` | `ata_prefail_now`, `nvme_advisory` |
    | `failed` | `overall_failed`, `nvme_critical` |
    | `unknown` | `missing`, `identity_mismatch`, `access_denied`, `sleeping`, `unsupported`, `timeout`, `invalid_response`, `probe_error` |

20. **P20 - Completeness.** One new result per configured drive, even if absent or inaccessible. A complete all-unknown observation publishes and exits 0. Invalid inventory, cancellation before commit or failed staging exits nonzero and leaves the old observation intact. Never combine new results with old rows.
21. **P21 - Snapshot.** Readers see either the complete old or new `/var/lib/motd-drive-health/status.json`. The directory and file belong to root and are not writable by group or others. File mode `0644`, maximum 65536 UTF-8 bytes. Only `schema_version:1`, UTC RFC3339 completion `observed_at` ending in `Z`, and a nonempty `drives` array sorted bytewise by label. Only `label`, `state`, `reason` per row.

    ```json
    {
      "schema_version": 1,
      "observed_at": "2026-12-12T00:00:04Z",
      "drives": [{"label": "Archive", "state": "unknown", "reason": "sleeping"}]
    }
    ```

22. **P22 - Readers.** Either client can consume each v1 producer independently. Failed socket reads omit containers; valid empty arrays retain zero counts in JSON. Enabled drive reporting distinguishes invalid or missing, older than 36 hours, and fresh. Fresh describes observation time, not health. A fresh unknown row still degrades the summary. Reading the snapshot never requests a probe.

## Changes and removal

23. **P23 - Migration.** Stage and verify one component at a time. Preserve account, group, reader access, linger, settings, socket, timer state and last valid snapshot. No overlapping listeners or polling owners. A failed change requires restoration of the prior verified installation or an explicit recovery path. Keep original publisher trust separate. See [package and service transitions](ROLLOUT.md).
24. **P24 - Removal.** Removing a package preserves operator state. Explicit administrative `uninstall` instead stops and disables the status service and removes its generated unit, tmpfiles rule, owned socket and selected agent configuration. Missing owned files are harmless. Preserve groups, membership, linger, workload definitions, Podman data and the independent drive inventory and snapshot. Retire the timer separately and remove unwanted report settings explicitly.
