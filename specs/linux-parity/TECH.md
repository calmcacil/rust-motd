# How motd builds a Linux 1.0.x report

[CLI P01-P33](PRODUCT.md) define the observable behavior. This document describes how the [released CLI](https://github.com/calmcacil/rust-motd/tree/v1.0.1/motd/src) obtains, validates and displays its inputs. The [producer implementation](../agent/linux-parity/TECH.md) owns service management and collection. The CLI needs neither privilege nor a running producer.

## Build identity

The [workspace](../../Cargo.toml) uses resolver 3, Rust 2024, one version and one lockfile for `rust-motd`, `motd-status-agent`, `motd-drive-health` and private `motd-protocol`. [mise](../../mise.toml) pins Rust 1.100.1 and Zig 0.14.1 for this baseline. `mise run build` installs the three development commands in `bin/`. The two `build-linux-*` tasks build the locked release profile for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. [Target configuration](../../.cargo/config.toml) selects `rust-lld` and the [C compiler adapter](../../tools/musl-cc). Distribution builds are static. HTTPS still needs trusted system CA certificates; monthly estimates depend on the host's local calendar.

A release profile alone does not give the CLI a published version. [Release assembly](../../tools/build-arch) checks the workspace version, extracts the 32-byte Ed25519 public key from `release/public.pem` and sets `MOTD_PUBLIC_KEY_HEX`, `MOTD_VERSION` and UTC `MOTD_BUILD_DATE` from the release inputs. It preserves the standalone binary before rebuilding only `motd` with the `deb` feature. [Distribution](../../motd/src/domain/mod.rs) is a compile-time decision, independent of the command name, install path or presence of dpkg. Packaged producers use the same executable bytes as standalone producers. See [delivery](ROLLOUT.md) for provenance and verification.

## Dispatch and data flow (P01-P05, P19)

[Parsing](../../motd/src/app/cli.rs) chooses a command before the report flag loop. [Dispatch](../../motd/src/app/mod.rs) owns output and exit status. Help and version are independent of configuration. The checker supplies the media policy and socket check to the same settings model the report uses. The wizard resolves its edit destination before reading answers. Package update refusal precedes cache, network and filesystem work.

For a report, load one settings object, resolve the filter, then plan eligible media jobs. This order determines which error a caller sees and prevents credentials from being sent on a failed invocation.

| Stage | Terminal | JSON |
| --- | --- | --- |
| Before collection | Render and flush the greeting. Look up a notice only for a versioned standalone build. | Skip both. |
| Shared observations | Request configured status with optional monthly counters, check reboot metadata and read an enabled snapshot. | Same, without requesting counters. |
| Host display | Collect terminal facts. Flush system and resource sections and, if needed, the media heading before waiting for media. | Skip terminal probes. Copy only configured tank and interface plus positive reboot state into `system`. |
| Completion | Collect media once and print rows in planned order. | Collect the same jobs and write one [dedicated report object](../../motd/src/output/json.rs) with LF. |

[Report values](../../motd/src/domain/report.rs) carry observations rather than settings or clients. Media results share [one text formatter](../../motd/src/output/mod.rs) between projections. Never serialize request jobs, which contain credentials. Diagnostics use cleaned labels and failure categories; transport errors can contain secret URLs and must not be printed verbatim.

## Config and persistence (P06-P13)

[Discovery](../../motd/src/config/mod.rs) uses link metadata. A dangling entry still selects that path. Report and checker follow a link to a regular file; the editor rejects a final symlink and asks for its real target. Nonblocking open and a second type check on the descriptor guard against special files. The original nonblank explicit path is used literally.

[Decoding](../../motd/src/config/decode.rs) preserves member order. Process repeated fields in sequence: later values can replace scalars and lists, nested objects accumulate fields. Legacy null scalar inputs leave existing defaults or values alone. Null service lists remain null; a null `container_status` or `header` clears that section. Within `header`, style and font require the exact lowercase choices and rainbow requires a boolean. Check for removed `system.compose_dir` before ordinary field validation. The [checker](../../motd/src/config/check.rs) counts enabled records before eligibility filtering; an invalid enabled record can raise several issues even though the report skips it.

The [wizard](../../motd/src/app/configure/mod.rs) preflights the parent with a temporary file and flushes each prompt. It writes all five service keys, preserving null versus empty lists. Entries retain name, URL and enabled state, omitting empty credentials. `system` retains `tank_mount` and `network` even when empty; omit an empty interface, absent socket, false drive flag and absent header.

[Save](../../motd/src/config/edit.rs) stages mode `0600` in the same directory, flushes and syncs the file, then locks the directory for compare-and-replace. Check the parent's device and inode and the original file's device, inode, change time with nanoseconds and length. Abort on drift. New files use no-clobber publication. Replace an existing file atomically and sync the directory. After a sync failure check the destination before retrying: the new settings may already be visible.

## Terminal facts (P14-P18)

[Hostname and Linux probes](../../motd/src/linux/mod.rs) use the caller's current environment. Take the first nonempty prefix before a dot in the kernel node name, otherwise the node name, clean controls and use `localhost` if empty. The [native renderer](../../motd/src/output/figlet.rs) loads the selected embedded font, merges adjacent glyph rows using the fonts' horizontal smushing rules and wraps before exceeding 79 cells plus newline. Hardblanks become spaces after composition. Only ASCII letters, digits, hyphens and periods are supported; a leading hyphen also selects the box fallback. The box width is the greater of 40 and the UTF-8 byte length of the greeting plus five. [Row layout](../../motd/src/output/terminal.rs) measures display cells before adding styling. An overflowing instance label gets up to 20 cells of whole graphemes followed by `…)`.

| Source | Calculation |
| --- | --- |
| `/etc/os-release`, `/proc/uptime`, `/proc/loadavg` | First `PRETTY_NAME=` with edge double quotes removed. First finite uptime token, clamped to zero and truncated to seconds. First three load tokens without numeric conversion. |
| `/proc/meminfo` | `MemTotal` minus `MemAvailable` in KiB. Missing available defaults to zero. Omit zero total, parse failure or invalid arithmetic. |
| `/proc`, filesystem statistics | Count numeric process directories. For each disk use block size times `f_blocks` and `f_bavail`, so reserved space is included in used space. Divide used by total for percentage, zero if total is zero. Round only at display. |
| `/sys/class/thermal/thermal_zone*/temp` | First integer from 1 to 150000 millidegrees in lexicographic path order. |
| Reboot markers | Follow normal metadata lookup. Only a not-found error at the first path permits the second lookup. Never read contents. |

[Session counting](../../motd/src/linux/sessions.rs) connects to `/run/dbus/system_bus_socket`, calls logind `ListSessions` and reads session `Class` for UIDs not yet counted. Count each UID once for `user` or `user-*`, excluding lingering managers. On failure or expiry of the 200 ms budget discard any partial count and count distinct first fields from `who`. A successful zero from either source is a real value.

[Bandwidth](../../motd/src/linux/bandwidth.rs) uses the trimmed configured interface or the first `00000000` destination in `/proc/net/route`, then `enp7s0` if no default route exists. The wizard instead suggests `eth0` when no route exists. Prefer the status response's matching interface; only automatic selection may take the first alternative from the agent. Otherwise try local `vnstat --json m -i IFACE`. Only an automatically selected interface and a failed command permit retry with `vnstat --json m`. For local output use the preferred ID or first interface.

Choose the first `traffic.month` entry matching the local year and month, otherwise the penultimate entry or the only entry. Reject an empty list, nonpositive year or month outside 1-12. Project each byte count by multiplying by days in the current month divided by today's day number. Omit both rows on failure. The 1.0.1 dependency update uses `ZonedDateTime` for this local date calculation.

Only these two [fallback helpers](../../motd/src/linux/helpers.rs) run during normal reporting. Resolve an executable in `/usr/bin:/usr/sbin:/bin:/sbin` and give the child that PATH, no shell, no stdin and no stderr forwarding. Each invocation has a 10 MiB stdout cap and two seconds for output and exit together. Kill the process group and reap the child on capture failure.

## Local readers

[Common timestamp parsing](../../motd/src/status/mod.rs) requires RFC3339 with `T`, seconds and `Z` or a numeric offset with colon. Reject leap seconds and annotations. Truncate fractional digits beyond nine and normalize output to UTC. Snapshot inputs additionally require a literal `Z`.

**Workloads (P09, P20-P21).** The [socket client](../../motd/src/status/containers/mod.rs) trims path and age and applies P07 defaults. Positive durations allow compound and fractional `ns`, `us`, `µs`, `μs`, `ms`, `s`, `m`, `h` and optional leading plus, within signed 64-bit nanoseconds. The checker also inspects the final socket entry without following links. Reports dial the resolved path directly.

Send HTTP/1.1 `GET /v1/status` with host `motd-status-agent`, `Accept: application/json` and `Connection: close`, without proxy, redirects or retries. The terminal adds `X-Motd-Bandwidth: 1`. Allow one second including body transfer. Require 200, `application/json` with valid optional parameters and at most 1 MiB. Read one extra byte to detect overflow.

[Validate at receipt](../../motd/src/status/containers/response.rs). Require integer version 1, age in the inclusive interval from minus five seconds through `max_age`, and an array of [v1 workloads](../../protocol/src/status.rs). Names must be nonblank and unique by exact string. Validate each state and health, sort bytewise and derive online flags and totals. Ignore extra fields and supplied aggregates. Decode optional traffic separately after validating workloads. A bad workload invalidates the response; bad traffic only loses the extension.

**Drives (P22-P23).** [Open the fixed directory](../../motd/src/status/drives/source.rs) without following a final link and open `status.json` relative to its descriptor, nonblocking and no-follow. Both opened objects require UID 0 and mode bits `0022` clear. Require a regular file, check length and read at most 65537 bytes to enforce a 65536-byte UTF-8 limit. The [closed v1 schema](../../protocol/src/drives.rs) and [label and verdict rules](../agent/linux-parity/PRODUCT.md#drive-health) apply to every row before reporting staleness. Sort and reject duplicates. A timestamp more than 300 seconds ahead is invalid. Valid observations over 36 hours old expose only status and time. File errors never discard an independent workload observation.

## Media requests

[Eligibility](../../motd/src/media/policy.rs) checks the original authority before URL normalization so alternative numeric hosts cannot expand the HTTP exception. Reject userinfo, backslashes, control characters and bad path escapes. The [client](../../motd/src/media/client.rs) appends routes to the base path stripped of trailing slashes. Each GET has sensitive per-request headers, a five-second timeout, no proxy, redirect or retry, and requires HTTP 200. Read up to 10 MiB plus one overflow byte. Decode by family regardless of response Content-Type.

[Workers](../../motd/src/media/mod.rs) claim an ordered job and its result slot together, then release the queue lock for the request. Up to eight jobs run at once. The timeout applies per request, not to the whole report: 160 eligible jobs can take 20 waves. Skipped entries have no slot; failed requests retain `unavailable` in theirs.

| Family | Route and authentication | Calculation (P24-P27) |
| --- | --- | --- |
| Plex | `/status/sessions`, `X-Plex-Token` | [XML](../../motd/src/media/plex.rs) root `size` gives active streams. Count `Video/TranscodeSession` with exact `videoDecision="transcode"`. Sum `Video/Session` bandwidth divided by 1000 for Mbps. Zero size wins. Reject DTDs and malformed documents. |
| Jellyfin | `/Sessions`, `X-Emby-Token` and `Authorization: MediaBrowser Token="TOKEN"` | Active if `NowPlayingItem` is present and non-null. Among active sessions count `PlayState.PlayMethod` equal to Transcode ignoring case. Sum positive `TranscodingInfo.Bitrate` and divide by 1000000. |
| Sonarr | `/api/v3/wanted/missing`, `X-Api-Key` | Positive `totalRecords`, otherwise length of `records`. |
| Radarr | `/api/v3/wanted/missing?excludeUnavailable=true`, `X-Api-Key` | Count returned available records, ignoring total. Null records and missing, null or false `isAvailable` do not count. Malformed non-null records count as in Go. No extra pages. |
| Seerr | `/api/v1/request/count`, `X-Api-Key` | Integer `pending`, default zero. |

The [JSON decoder](../../motd/src/media/json.rs) folds session and record arrays one item at a time. Unrelated fields do not affect totals. A missing optional count differs from a body that fails decoding.

## Updates and migration (P28-P33)

A notice may use the [cache](../../motd/src/update/cache.rs) at `rust-motd/motd-version-check` below absolute `XDG_CACHE_HOME`, otherwise absolute `HOME` plus `.cache`. Only a regular non-symlink file up to 4096 bytes with `checked_at` in Unix seconds and stable `latest` is accepted. Age must be 0-900 seconds inclusive. Cache replacement is atomic and best effort. Explicit updates always use a live lookup.

1. [Lookup](../../motd/src/update/release.rs) uses `https://api.github.com/repos/calmcacil/rust-motd/releases/latest`, verified HTTPS, no proxy, HTTP 200, five seconds per request and metadata under 1 MiB. Require a public stable `vX.Y.Z`. Compare semantic precedence without build metadata. `dev` has no automatic upgrade path. Force bypasses only comparison and consent.
2. [Lock the installation](../../motd/src/update/install.rs) after consent. Resolve the running path, try-lock its directory, open `/proc/self/exe`, create a private `0700` directory on the destination filesystem and compare device and inode with the destination. Recheck before replacement.
3. [Verify](../../motd/src/update/verify.rs) exactly one matching URL per required asset for this repository and tag. Only asset requests can follow up to three HTTPS redirects to the allowed GitHub storage hosts. Enforce advertised and received sizes. Authenticate the exact `checksums.txt` bytes (under 64 KiB) with the embedded key and 64-byte Ed25519 signature before selecting the digest. Require unique simple basenames and 64 hexadecimal SHA-256 digits per row.
4. Stream the chosen raw `motd-linux-ARCH` into a new private file, at most 100 MiB. Check digest and little-endian ELF64 machine before making it executable. Sync at `0755` and require staged `-v` with a cleared environment to report the tag's version successfully within two seconds.
5. Sync a private backup of the running executable and its permissions, then rename the staged file into place and sync the parent. A failed rename retains the original. A failed directory sync triggers an atomic restore and second sync. If restoration fails, keep the work directory and report the backup path. A successful transaction discards its temporary backup.

The [standalone installer](../../install.sh) instead verifies the signed archive and streams its sole regular member into private staging. A clean install can add a `0600` sample with empty lists, default agent, `/mnt/tank` and `eth0` only when neither JSON nor YAML would be shadowed. The [package helper](../../install-deb.sh) authenticates a selected version, checks dpkg architecture, ownership and diversions, then verifies installed bytes before migrating a local shadow. Both use [migration checks](../../packaging/migration.sh): an operator-verified independent executable `.pre-rust` copy must match byte for byte. ELF and version-string recognition alone do not authenticate the old publisher. Keep that copy and any `motd.pre-deb.*` outside the updater transaction.

See [CLI verification](VERIFICATION.md) for observable boundaries and [installation](../../docs/INSTALL.md) for trust, PATH resolution and rollback.
