# Producer implementation: Linux 1.0.x

## Context

[Producer behavior](PRODUCT.md) defines the public interface. The [v1.0.1 sources](https://github.com/calmcacil/rust-motd/tree/34f147998c223895d5763fdc5c62490039137d91) implement two independent processes. They share [wire types](../../../protocol/src/lib.rs), not system privileges or runtime state. The CLI owns [freshness, aggregation for display and fallbacks](../../linux-parity/TECH.md#local-readers).

## Owner and service lifecycle (P01-P08, P23-P24)

[Dispatch](../../../status-agent/src/main.rs) separates the cheap version path from UTF-8 operational arguments and account lookup. [Config loading](../../../status-agent/src/config/mod.rs) normalizes null and case variants for readers. Installation instead compares an existing owner's actual file with the requested settings and preserves matching bytes. A differing path, account or configuration is not an implicit upgrade.

[Installation](../../../status-agent/src/install/mod.rs) requires real and effective root. It locks the trusted system unit directory, verifies account and non-root group IDs, pins directories, checks executable identity against `/proc/self/exe` and refuses unsafe paths and symlinks. It checks the user runtime and bus, including a user-manager query under the selected identity. Enabling linger is a persistent preflight change outside the file rollback transaction.

| Resource | Invariant |
| --- | --- |
| Selected configuration | Owner and primary group, `0600`. No recursive ownership changes. |
| `/etc/systemd/system/motd-status-agent.service` | Root `0644`; records `AgentConfig` and `AgentSocket`. Requires and follows `user@UID.service`. Owner as `User`, reader group as `Group`, primary group supplementary. Set HOME, `/run/user/UID` and its session bus; quote paths and systemd specifiers. Absolute `serve --config PATH --user USER`, restart on failure after two seconds, multi-user target. |
| `/etc/tmpfiles.d/motd-status-agent.conf` | Root `0644`; recreates `/run/motd-status` as owner:group, `02750`. A different volatile parent needs independent provisioning. |
| [Unix socket](../../../status-agent/src/socket/mod.rs) | Mode `0660`, configured group. A private `0600` sibling `.owner` marker records `device:inode`. Check identity and liveness before reclaiming stale entries. Never unlink a replacement on shutdown. |

The [manager adapter](../../../status-agent/src/install/system.rs) uses absolute administrative tools with a restricted environment. Capture prior enablement and activity, quiesce before replacing files, apply tmpfiles, reload, enable/start and check the endpoint. On failure attempt restoration of old files and manager state and report incomplete recovery. Uninstall verifies the selected owner and pinned parent before removal. `systemctl` is an administrative prerequisite; no per-request `systemctl` process is needed.

## Request lifetime (P09-P14)

1. [HTTP admission](../../../status-agent/src/http/mod.rs) permits 32 active handlers and up to 32 bounded rejection handlers. Excess connections can close. Require CRLF framing, a single valid Host, at most one zero Content-Length and no Transfer-Encoding or buffered payload. Read up to 8192 bytes within two seconds. Watch for disconnect or additional input during collection. Bound writes to three seconds and close after one response.
2. Start one monotonic 750 ms deadline for discovery, unit lookup, inspection and optional traffic. [Command supervision](../../../status-agent/src/command.rs) caps child processes across all requests at 32, disables stdin, drains stdout and stderr concurrently with 256 KiB limits each and holds permits through cleanup. Cancellation or lost consumers terminate pending work. Never forward raw child output to the reader.
3. [Inventory](../../../status-agent/src/quadlet/inventory.rs) scans the owner's direct Quadlet entries once. Ignore directories, blank lines and `#`/`;` comments. In `[Container]` or `[Service]` split at the first equals, trim, and use the last `Pod`, `HealthCmd` and `Type`. Recognize `oneshot` case-insensitively. Resolve pod membership after enumeration. Use stems, not `ContainerName` or IDs. Check Podman availability even with no definitions; empty discovery needs no user bus query.
4. [Collection](../../../status-agent/src/quadlet/mod.rs) groups definitions by member count, up to eight per group. On one owner session bus, [load each unit without starting it](../../../status-agent/src/quadlet/systemd.rs) using `LoadUnit` for `NAME.service` or `NAME-pod.service`. Read `Unit.ActiveState` and `Service.Result` concurrently. A failed lookup yields unknown state with no health. Result `failed` wins. Inactive with empty/success result is stopped; success exempts completed one-shots. Active or otherwise unresolved units proceed to inspection.
5. [Podman inspection](../../../status-agent/src/quadlet/lookup.rs) takes one member per active definition per round. Batch multiple names in `podman inspect --type container --format ... --`, returning name, status, exit code and health. Match by name, never position. Isolate unresolved names with individual lookups within the original deadline. Pod siblings stay serial. Map `running` directly; `created`, `configured`, `exited`, `stopped` normally mean stopped. An exited one-shot with exit 0 contributes nothing; nonzero means failed. Missing inspection data is unknown. Fold state and applicable checks separately per P10-P11.
6. If requested, run [monthly traffic collection](../../../status-agent/src/bandwidth.rs) concurrently via `/usr/bin/vnstat --json m 2`. The [optional projection](../../../protocol/src/status.rs) accepts interface `name` as an alias for `id` and publishes `bandwidth.interfaces[].id` with `traffic.month[]` containing `date.year`, `date.month`, `rx` and `tx` bytes. Missing IDs, empty interfaces, command failure, invalid JSON or timeout omit the extension.
7. Stamp completion once, sort and reject invalid names. Encode within 1 MiB including LF, dropping optional traffic first if necessary. Send `application/json`, explicit Content-Length and `Connection: close`. Never return a partial inventory on collection failure.

Errors use `{"protocol_version":1,"error":{"code":"bad_request","message":"invalid HTTP request"}}`. Invalid or stalled transport can close without a body.

| HTTP | Code and cause |
| --- | --- |
| 400 / 404 / 405 | `bad_request` for invalid framing, query or version; `not_found` for wrong path; `method_not_allowed` for wrong method |
| 403 | `permission_denied` during discovery |
| 500 | `internal_error` for failed collection or `response_too_large` after dropping traffic |
| 503 | `runtime_unavailable` for an unavailable runtime or `internal_error` at capacity |
| 504 | `collection_timeout` for expired workload collection |

## Daily collection (P15-P22)

The [service](../../../drive-health/contrib/motd-drive-health.service) runs the standalone command under `/usr/local/bin` or the packaged one under `/usr/bin`. It has a six-minute start timeout, `StateDirectory=motd-drive-health` mode `0755`, umask `0022`, strict system protection, protected homes, private network, AF_UNIX only and no new privileges. It needs device visibility. The [persistent timer](../../../drive-health/contrib/motd-drive-health.timer) and systemd service identity provide scheduling and coalescing, not a lock across unrelated manual processes.

[Inventory](../../../drive-health/src/inventory/mod.rs) checks the opened nonblocking, no-follow config descriptor and bounded contents. Validate P16-P17 and a 255-byte maximum ID. Resolve whole block devices and sysfs topology before probing. Duplicate block numbers or controller aliases invalidate the inventory. A missing device instead gets its own row. Verify the configured identity against the selected ATA model/serial or NVMe namespace, controller and identifier evidence before classification.

[Probing](../../../drive-health/src/probe/mod.rs) uses only `/usr/sbin/smartctl` with separate arguments `-j -i -H -A -d ata` or `-d nvme`. For ATA require confirmed version 7.3 or newer and add `-n standby,3,5`. Exit 3 means sleeping and 5 unsupported before interpreting other exit bits. A command-line error is a probe error; distinguish disappeared devices from denied access. Stop on the per-probe bounds in P18; do not retry through another device type.

[Classification](../../../drive-health/src/verdict/mod.rs) produces one [typed verdict](../../../protocol/src/drives.rs), which determines the only valid state/reason pair. After identity validation, failed overall status or exit bit 3 wins. ATA requires available and enabled SMART, overall status and a nonempty attribute table. An updated prefailure attribute with positive threshold and current value at or below it warns. For NVMe a byte mask of `0x0d` indicates critical bits; otherwise require overall status, treat `0x72` bits as advisory and unrecognized remaining bits as a probe error. Unexplained command failure or prefailure bits 2 or 4 prevent a pass; historical bits alone do not.

[Publication](../../../drive-health/src/publish/mod.rs) validates every row, sorts and timestamps once, checks size, syncs a private same-directory stage at final mode `0644`, checks cancellation and atomically renames it over `status.json`. Sync the parent; report a post-commit durability error separately. SIGINT/SIGTERM before commit must not advance freshness. Journal output identifies labels and normalized verdicts, not raw SMART data.

## Verification

Use the [producer matrix](VERIFICATION.md) for affected operations. V01-V04 and V12 cover lifecycle and access, V05-V07 workload discovery and transport, V08-V10 drive collection and publication, V11 both clients, V13-V14 distribution. Keep privileged changes on a given host serial. The native builds for independent architectures can run in parallel; both must reach the same revision before assembly.
