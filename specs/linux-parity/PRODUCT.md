# motd: Linux 1.0.x CLI contract

`motd` gives an unprivileged user a readable login report or a compact JSON document. A plain invocation works without settings. The same executable checks and edits configuration. Only a standalone build can update itself. The [stable specification](../CONSOLIDATION.md) covers the optional producers and distribution channels.

## Commands, flags and output

1. **P01 - Report.** `motd` prints once to stdout and exits without prompting. Missing optional tools, devices, networks, services or observations yield a partial report, not a login failure. Reporting never edits configuration, controls services, requests privilege or installs software.
2. **P02 - Parsing.** Only `configure`, `check-config` or `self-update` in the first argument selects a subcommand. `motd -d check-config` is a report. Report flags are `-h`, `-v`, `-d`, `-config PATH`, `-no-config`, `-json`, `-no-color` and `-services LIST`. Accept one or two hyphens and strings inline with `=` or in the next argument. Bare boolean flags mean true. After `=` accept `1`, `t`, `T`, `true`, `True`, `TRUE` or `0`, `f`, `F`, `false`, `False`, `FALSE`. Last occurrence wins. No bundles. Stop at `--`, `-` or the first positional argument. Report and checker ignore the remainder.
3. **P03 - Help and version.** After parsing, `-h` wins over `-v`. Both write to stdout and exit 0 without probes or config access. Help lists commands, flags and optional locations. Version is `MOTD Script vX.Y.Z (Built DDMMYY)` plus LF, using the UTC build date; without release metadata it is `MOTD Script vdev (Built unknown)`. Top-level `-help` or `--help` writes flag usage to stderr and exits 0. Bad flags, missing values, bad booleans and help for the checker or wizard write usage to stderr and exit 2.
4. **P04 - Selection.** Load settings first. Split `-services` on commas, trim, ignore empty tokens, match case-insensitively and remove duplicates. Empty means all. Only `plex,jellyfin,sonarr,radarr,seerr` are valid. An unknown name produces `Error: unknown service "name"` and exit 1 even with `-no-config`. Selection neither enables entries nor reorders them, and has no effect on local sources.
5. **P05 - Streams.** A successful report exits 0. Report configuration and selection errors go to stdout with exit 1, even for `-json`; callers must check status before decoding. An output failure exits 1 without a second document. `-d` sends `[DEBUG] ` diagnostics to stderr only. Keep credentials, URL secrets, raw responses, device identifiers and untrusted control characters out of diagnostics. JSON, `-no-color` and nonempty `NO_COLOR` suppress styling; redirection alone does not.

## Configuration

6. **P06 - Discovery.** `-no-config` ignores even an explicit path. Otherwise a nonblank `-config` selects only that file. Without it, use the first existing JSON file in `$HOME/.config/motd/` then `/opt/motd/`, named `config.json`. Skip the user location without HOME. Neither the working directory nor `XDG_CONFIG_HOME` participates. Only absence permits fallback; an unreadable, nonregular or invalid file fails. Never merge files. If both JSON files are absent, look for `config.yml` then `config.yaml` in each directory. Report the legacy path, JSON target and [manual migration](../../MIGRATE_v2.md) instead of converting. No files means empty settings.
7. **P07 - Schema.** Accept one non-null JSON object, including `{}`, with surrounding whitespace. Reject trailing documents, unknown keys and wrong types. Match known keys case-insensitively; write canonical lowercase names. `system.compose_dir` even when null produces specific migration guidance to `system.container_status.socket_path` and `motd-status-agent`. All sections are optional. See the [sample](../../config.json.sample).

   | Key | Meaning when present | Default |
   | --- | --- | --- |
   | `services.<family>` | Ordered array of instances or null. Each has strings `name`, `url`, `token`, `api_key` and boolean `enabled`. | No instances. Empty strings, disabled. A null element is disabled. |
   | `system.tank_mount` | Extra filesystem path. | Empty: skip. |
   | `system.network.interface` | Preferred monthly traffic interface. | Empty: automatic. |
   | `system.container_status` | Object with `socket_path` and `max_age` strings. `{}` enables defaults. | Absent/null: off. Blank values use `/var/run/motd-status/agent.sock` and `30s`. |
   | `system.drive_health` | Read the last disk snapshot. | `false` |
   | `header` | Rust-only object. `style`: `figlet`, `box`, `plain`, `none`. `font`: `standard`, `small`, `slant`, `big`. `rainbow`: boolean. | `figlet`, `standard`, `true`. Omit the section for Go readers. |

8. **P08 - Diagnostics.** `motd check-config [-config PATH] [-json] [-no-color]` uses the same discovery and decoding. A load failure produces one error. Otherwise list all findings in family order, then socket, then tank. No issues, including absent optional config, gives `info: Config OK.`. Text uses one `level: message` per line with green info, yellow warning or red error prefix. JSON uses `{"ok":true,"issues":[{"level":"info","message":"Config OK."}]}` or the ordered findings. Only errors set `ok:false` and exit 1. No media, drive, bandwidth or release probes.
9. **P09 - Checks.** For each family, flag more than 32 **enabled** entries before checking each enabled `family[index]` at its zero-based input position. Check missing URL, missing credential, invalid nonempty URL and remote plaintext separately in that order. Names are optional. A configured socket needs an absolute path and positive duration. A missing socket warns; an inaccessible path, symlink, wrong type or invalid live response errors. Query a valid socket once. A configured tank that is not a directory warns. Do not require the interface to exist.
10. **P10 - Edit target.** `motd configure [-config PATH] [-no-color]` rejects leftovers with exit 2. Edit or create the named file, otherwise edit the discovery winner or create at the highest priority location. Honor legacy detection. Check parent writability and existing contents before prompting. Report create/edit state and target. Refuse malformed files and unsafe edits; suggest `-config` for unwritable locations.
11. **P11 - System prompts.** Ask for interface (existing, default route, then `eth0`), tank (existing or empty), then setup agent `[y/N]` or keep agent `[Y/n]`. No removes the block. Yes asks for socket and maximum age, retaining existing values or P07 defaults. Trim answers; blank keeps defaults. Accept `y/yes/n/no` without case sensitivity, otherwise use the suggested answer. The wizard preserves file-only `header` and `drive_health` settings.
12. **P12 - Service prompts.** Follow P04 order. For an empty family offer setup, default no. Yes adds one enabled instance. Ask name, URL and credential. Defaults are `Main:32400`, `Main:8096`, `HD:8989`, `HD:7878`, `Main:5055` (name and port at `http://localhost`). Show only the URL origin or an invalid marker; mask a stored credential as `******`. Blank retains the full stored value. Warn on remote HTTP; the report blocks it. For existing lists show numbered instances and `[Y/n/d]`. `n/no` skips, `d/del/delete` asks in reverse order and deletes only on explicit `y`, otherwise edit in order preserving `enabled`. Add more instances or toggle them in JSON.
13. **P13 - Save.** Require complete newline-terminated answers, including piped input. Early EOF cancels without saving. Preserve untouched settings and list order. Create parents as needed and atomically publish two-space-indented JSON with LF and mode `0600`. Refuse concurrent changes. Before replacement a failure leaves the old file intact; a failed directory sync after replacement reports uncertain durability. Print the saved path on success. Errors exit nonzero.

## Terminal and JSON reports

14. **P14 - Greeting.** Use the short hostname or `localhost`. A visible greeting starts with a blank line. Native FIGlet uses the bundled fonts, trims trailing whitespace and cycles red, yellow, green, cyan, blue and magenta by line. Disabling rainbow removes banner color. Unsupported names or `box` use a bold cyan double-rule `Connected to: HOST` box, at least 40 columns wide. `plain` prints the greeting on one line; `none` suppresses it. An optional standalone update notice follows.
15. **P15 - Layout.** Show `System Information`, then `Services & Resources`, then `Media Services` only for eligible jobs. Each bold cyan heading has a preceding blank line. End with a blank line. Dot-pad labels to 22 terminal cells before `: ` and the normally blue value. Keep long system labels intact. Shorten overflowing instance labels only, fitting whole grapheme clusters before `…)`. Combining marks, wide glyphs and joined emoji must align. JSON keeps full labels.

    ```text
    ━━━ System Information ━━━
    OS Release............: Debian GNU/Linux 13 (trixie)
    Uptime................: 1 day, 2 minutes
    CPU Load..............: 0.14, 0.20, 0.10
    Memory................: 1.50 GB / 8.00 GB
    Reboot................: Required
    Drives................: degraded: Cache (failed)

    ━━━ Services & Resources ━━━
    Containers............: 2 of 5 online
    Processes.............: 124
    Logged in users.......: 1
    Disk (/)..............: 10.00 GB / 40.00 GB (25% used)

    ━━━ Media Services ━━━
    Plex (Main)...........: No active streams
    ```

16. **P16 - System rows.** In order show `OS Release` (fallback `Unknown`), `Uptime` (`unknown`), `CPU Load` (three original values separated by comma-space or empty), then optional `Memory`, `Bandwidth (rx)`, `Bandwidth (tx)`, `Reboot`, `Drives`. Uptime lists nonzero whole days, hours and minutes with correct plurals or `0 minutes`. Memory shows used / total. Both traffic rows show monthly usage and projected month-end total (`1.00 GB / 2.00 GB est`). Prefer traffic from the configured agent; fall back to local vnStat. GB means 1024 cubed bytes with two decimals.
17. **P17 - Resources.** In order show `Containers`, `Processes`, `Logged in users`, `Disk (/)`, `Disk (PATH)` for the tank, then red `CPU Temperature` in whole degrees Celsius. Omit unavailable rows independently. Count distinct interactive users via logind; a real zero is authoritative. Use `who` only on failure. Disks use space available to unprivileged users to calculate usage, showing used / total and whole percent used. A tank may share the root filesystem.
18. **P18 - Reboot signal.** Even under `-no-config`, check `/run/reboot-required`, then `/var/run/reboot-required` only if absent. A regular file gives yellow `Required` and `system.reboot_required:true`; otherwise omit both. Read metadata only, never run package commands or infer state outside the current environment. Unexpected lookup errors are debug-only.
19. **P19 - JSON projection.** A successful `-json` writes one UTF-8 object with two-space indentation and LF. Always include the unprefixed `version` string and `system` object. Include only nonempty configured `tank_mount` and `interface`, and a positive reboot signal there. No banner, update notice, inferred interface, terminal metrics, logind or traffic lookup. Optional top-level `containers`, `drive_health` and `media` are omitted when absent. Preserve array order; object key order is immaterial. A minimal release report without a reboot marker is:

    ```json
    {
      "version": "1.0.1",
      "system": {}
    }
    ```

## Local observations

20. **P20 - Socket.** Only when configured, request `GET /v1/status` once over the Unix socket within one second. No retry, cache, token, runtime access or network fallback. Terminal mode alone requests `X-Motd-Bandwidth: 1`. A missing, refused, malformed, oversized or stale response omits containers. Accept observations no older than `max_age` and at most five seconds ahead, inclusive. Missing or malformed optional traffic does not invalidate workloads.
21. **P21 - Workloads.** A workload is online only if `running` and `healthy` or `none`. Derive totals locally. Show green `All workloads online` or yellow `X of Y online`, never individual names in the terminal. JSON `containers` contains integer `protocol_version:1`, UTC `observed_at`, integer `online` and `total`, string `status` and name-sorted `workloads` with `name`, `state`, `health` and boolean `online`. A valid empty list gives no terminal row but JSON counts 0, `status:"0 workloads"` and `workloads:[]`. Null is invalid.
22. **P22 - Snapshot.** When enabled read `/var/lib/motd-drive-health/status.json` once. Never open a device, run SMART tools, wait for a collector or request a refresh. Reject missing, unsafe or malformed data and timestamps over five minutes ahead as `unavailable`. Valid data older than 36 hours is `stale`; exactly 36 hours is fresh. Use `observed_at`, never mtime.
23. **P23 - Drive results.** Show `healthy` only for an all-healthy fresh observation. Otherwise list every affected label in sorted order, e.g. `degraded: Archive (unknown), Cache (failed), Mirror (warning)`. `unknown` is inconclusive. JSON `drive_health.status` is `fresh`, `stale` or `unavailable`. Include UTC `observed_at` for fresh or stale only. Include all sorted `{label,state,reason}` rows in `drives` only when fresh. Never show hardware IDs or raw telemetry. See [producer P15-P22](../agent/linux-parity/PRODUCT.md#drive-health).

## Media

24. **P24 - Eligibility.** Visit families in P04 order and instances in file order. Take the first 32 eligible per family without deduplicating. Require selected family, enabled entry, URL with host and no userinfo, and nonempty `token` for Plex/Jellyfin or `api_key` otherwise. Use HTTPS except literal HTTP loopback `localhost`, `127.0.0.1` or `[::1]`. Skip invalid entries without sending credentials. Label an empty or literal `Default` name with just the title-cased family, otherwise `Family (name)`.
25. **P25 - Results.** Use at most eight concurrent requests, five seconds each. Display in plan order. Timeout, redirect, transport, non-200 or decoding failure produces yellow `unavailable`, never a zero count. Omit empty JSON `media`; otherwise items look like `{"name":"Plex","status":"ok","text":"No active streams"}` or `{"name":"Plex","status":"error","text":"unavailable","error":"unavailable"}`. No endpoint or credential fields.
26. **P26 - Streams.** For Plex and active Jellyfin sessions show green `No active streams` at zero, yellow `N streams` otherwise, or red `N streams, T transcodes` when transcoding. Retain plurals for one. Append ` (B.BB Mbps)` for active Plex and for Jellyfin with positive bitrate only.
27. **P27 - Counts.** Sonarr reports missing episodes, Radarr available missing movies, Seerr pending requests. Green at zero (`No missing episodes`, `No missing movies`, `No pending requests`); yellow singular at one (`1 pending request`) or plural otherwise. See [request and counting rules](TECH.md#media-requests).

## Installation and updates

28. **P28 - Identity.** The publisher is `calmcacil/rust-motd`. Switching from Go is explicit. Stage the verified executable by absolute path, compare version, checker, terminal and JSON, and retain the original bytes and command resolution. Preserve profile lines, JSON and producer ownership. Follow the [installation and rollback guide](../../docs/INSTALL.md).
29. **P29 - Standalone.** Support source builds, verified raw binaries and single-member archives. `install.sh` accepts `-h/--help`, `-d/--dir`, `-c/--config-dir`, `--migrate`. Flags override `INSTALL_DIR` and `CONFIG_DIR`, default `/usr/local/bin` and `~/.config/motd`. User-writable destinations work without root. Refuse missing values, unsupported targets, failed verification and unsafe takeover. Replacing a recognized unmanaged binary requires explicit migration and an independent matching `.pre-rust` copy. On a clean install create a private sample only if it will not shadow settings. Never edit profiles or PAM.
30. **P30 - Debian.** `rust-motd` installs `/usr/bin/motd`, copyright and a sample only. It conflicts with `go-motd` and suggests both producers. Use signed APT or `install-deb.sh X.Y.Z [--migrate]`. The helper verifies identity and installed bytes, refuses collisions, does not add sources and warns about local shadowing. Only explicit migration backs up a recognized local executable and atomically replaces it with a compatibility link. Package builds never check for release notices and reject `self-update` including `--force` on stderr with exit 1 and package guidance.
31. **P31 - Notice.** Only a versioned standalone terminal report can show `⚠ An update is available for motd (CURRENT → LATEST). Run 'motd self-update' to upgrade.` Use a separate 15-minute Rust cache. Silent lookup failure never blocks a useful report. No automatic payload download.
32. **P32 - Consent.** Standalone `motd self-update` checks live and prints current and latest versions. Without a newer version, exit 0. When newer, prompt `Update? [y/N]: ` only on a terminal. Only newline-terminated `y` or `yes`, case-insensitive, confirms. Decline, EOF and noninteractive input cancel successfully; noninteractive output explains `--force`. Only `--force` immediately after the subcommand authorizes unattended replacement even for equal or older versions. Other trailing arguments, including `-force`, are ignored. Verification is mandatory.
33. **P33 - Recovery.** Check destination access before payload download. Fail closed for a busy or changed installation, failed transfer, bad signature, wrong digest, platform or version. Report the failing stage and exit 1. Preserve or restore the previous executable; identify a retained backup if rollback fails. Successful replacement exits 0 and the next `-v` shows the new version. Standalone rollback restores saved bytes; package rollback selects an authenticated version. Returning to Go restores its own trust, package or binary and command resolution.
