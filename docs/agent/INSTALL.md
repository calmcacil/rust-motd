# Install Rust MOTD Agent on Linux

Choose status, daily drive health, or both. They operate independently. Existing installations should use **Switch and recover** below. Run administrative steps only on an approved host; stop on unexpected output. Commands assume Bash and systemd.

## Verify before installing

Pin a reviewed Rust release and obtain its public PEM and SHA-256 fingerprint through independent trusted channels. Without both, stop. A Go or Rust MOTD key, a checksum alone or a key downloaded alongside the files cannot establish this publisher's identity.

Use a trusted source checkout of that revision for `packaging/release`, `Cargo.toml` and `contrib/`. Download all eight assets from the approved `rust-motd-agent` release to a new private directory: both `motd-{status-agent,drive-health}-linux-{amd64,arm64}` pairs, `motd-drive-health.service`, `motd-drive-health.timer`, `checksums.txt` and `checksums.txt.sig`. Reject duplicate names before saving. Set `bundle` and `key` to absolute paths outside each other. Use GNU coreutils, diffutils, grep, sed and OpenSSL 3.

```bash
set -o pipefail
tag=v1.0.0
bundle=$HOME/downloads/rust-motd-agent-$tag
key=$HOME/trusted/rust-motd-agent.pem
openssl pkey -pubin -in "$key" -pubout -outform DER | sha256sum
```

Compare the entire hex digest to the independently confirmed fingerprint. Only on an exact match, from the trusted checkout:

```bash
packaging/release verify "$tag" "$bundle" "$key" || exit 1
case $(uname -m) in
  x86_64) arch=amd64 ;;
  aarch64|arm64) arch=arm64 ;;
  *) echo 'unsupported architecture' >&2; exit 1 ;;
esac
status=$bundle/motd-status-agent-linux-$arch
drive=$bundle/motd-drive-health-linux-$arch
agent=/usr/local/bin/motd-status-agent
collector=/usr/local/bin/motd-drive-health
units=/etc/systemd/system
chmod 0755 "$status" "$drive"
"$status" version
cat "$bundle"/motd-drive-health.{service,timer}
```

Require exactly `v1.0.0` for this revision. Check the service runs `/usr/local/bin/motd-drive-health` as a root one-shot with a six-minute timeout, and the timer is daily and persistent. Never run the collector for a version check: no arguments requests collection. Keep verified files protected from modification through installation.

## New status service

Choose one existing non-root workload owner with rootless Podman, Quadlets directly in `~/.config/containers/systemd`, and a working user manager and session bus. The installer needs `/usr/bin/curl` and `/usr/sbin/runuser` to verify the socket as the owner. Set the dedicated reader group and actual reader login. Check the owner and runtime first:

```bash
owner=media
group=motd-status
reader=alice
socket=/var/run/motd-status/agent.sock
id "$owner"
loginctl show-user "$owner" -p Linger -p RuntimePath
runtime=$(loginctl show-user "$owner" -p RuntimePath --value)
sudo -u "$owner" -H env XDG_RUNTIME_DIR="$runtime" DBUS_SESSION_BUS_ADDRESS="unix:path=$runtime/bus" systemctl --user is-system-running
sudo -u "$owner" -H env XDG_RUNTIME_DIR="$runtime" podman info >/dev/null
getent group "$group"
```

If needed, have the owner log in to initialize the runtime. Create the group with `sudo groupadd --system "$group"` only if absent. For each approved reader run `sudo usermod -aG "$group" "$reader"`, then start a new login session. Grant no Podman API access. Use `--linger=true` to enable persistence after logout and reboot. `--linger=false` leaves existing linger alone; without linger the user manager may disappear at logout.

```bash
sudo install -o root -g root -m 0755 "$status" "$agent"
sudo "$agent" install --user "$owner" --group "$group" --socket "$socket" --linger=true
sudo -u "$owner" -H "$agent" check --user "$owner"
sudo systemctl is-enabled motd-status-agent.service
sudo systemctl is-active motd-status-agent.service
sudo systemctl show motd-status-agent.service -p User -p Group -p ExecStart
stat -c '%U:%G %a %F %n' /run/motd-status "$socket" "$socket.owner"
```

The system unit must run as the owner with the reader group. Check the owner's `~/.config/motd-status-agent/config.json` is private (0600). It holds `user`, `group`, `socket_path` and `linger`. For a custom absolute config use the same `--config PATH` on install, check and uninstall. `/etc/tmpfiles.d/motd-status-agent.conf` provisions `/run/motd-status` (owner:group, 02750) even with a custom socket. Provision a separate dedicated parent with those permissions and its own persistent tmpfiles rule for other volatile paths. Avoid shared parents and symlinks. Expect socket 0660 and owner marker 0600.

Run as the owner and again in a fresh reader login, setting `socket` to the configured path in each shell:

```bash
curl -fsS --http1.1 --unix-socket "$socket" http://localhost/v1/status
```

Require `protocol_version: 1`, current UTC `observed_at` and a sorted `workloads` array. Empty is valid. An unrelated user should be denied. Repeat after logout and reboot when persistence is required. `check` alone does not query workloads.

## New daily collection

Use smartmontools 7.3 or newer at `/usr/sbin/smartctl` (`/usr/sbin/smartctl --version`). Assign only one polling owner per physical device; exclude devices already polled by `smartd` or another monitor. Check existing timers and inventory privately. Prepare `inventory.json` in a private directory, replacing the examples with whole-device basenames from `/dev/disk/by-id/`:

```json
{"drives":[{"id":"ata-MODEL_SERIAL","label":"Archive","kind":"ata"},{"id":"nvme-MODEL_SERIAL_1","label":"Cache","kind":"nvme"}]}
```

Use 1-32 distinct devices, one namespace per NVMe controller, no partitions, paths, aliases or additional fields. NVMe also accepts `nvme-eui.` plus 16 or 32 hex digits or `nvme-nguid.` plus 32. Use unique printable ASCII labels (1-32 bytes, no edge spaces); labels are public. Keep the regular config file within 64 KiB and root-owned without group or other write access.

```bash
sudo install -o root -g root -m 0755 "$drive" "$collector"
sudo install -o root -g root -m 0644 "$bundle"/motd-drive-health.{service,timer} "$units/"
sudo install -d -o root -g root -m 0700 /etc/motd-drive-health
sudo install -o root -g root -m 0600 inventory.json /etc/motd-drive-health/config.json
sudo systemctl daemon-reload
sudo systemctl cat motd-drive-health.service motd-drive-health.timer
sudo systemctl start motd-drive-health.service
sudo journalctl -u motd-drive-health.service -n 20 --no-pager
stat -c '%U:%G %a %n' /var/lib/motd-drive-health{,/status.json}
cat /var/lib/motd-drive-health/status.json
```

Use only the service to collect. Confirm an unprivileged reader sees a root-owned 0644 snapshot in a root-owned, non-writable-to-others directory, `schema_version: 1`, UTC completion time and one sorted `label`, `state`, `reason` row per device. Sleeping ATA can report `unknown` without waking it. A complete all-unknown run can be fresh; review reasons before enabling. Invalid inventory or failed publication leaves the previous observation in place.

```bash
sudo systemctl enable --now motd-drive-health.timer
systemctl list-timers --all motd-drive-health.timer
```

The timer runs daily in local time and can catch up once immediately. Starting the service while active coalesces requests. No collection runs at login.

## Readers and diagnosis

Merge only enabled sections into each Go or Rust MOTD configuration. Existing v1 readers need no changes for a producer swap.

```json
{"system":{"container_status":{"socket_path":"/var/run/motd-status/agent.sock","max_age":"30s"},"drive_health":true}}
```

As each reader run `motd check-config`, `motd -no-color` and `motd -json` with each client on its own path. Compare to the curl response and snapshot. Missing status omits containers; an empty inventory retains zero counts. Only running stacks with `healthy` or `none` count as online. Drive reports older than 36 hours are stale; check host time for observations over five minutes ahead.

For access failures inspect `id`, directory traversal, the socket group and a fresh login. Check `sudo journalctl -u motd-status-agent.service -n 50 --no-pager`, the owner bus, linger and tmpfiles rule if startup fails. Inspect the owner's Quadlets, user services and Podman for missing or unknown stacks. For failed collection inspect timer, journal, config permissions, identity and smartctl version. Keep device IDs and raw reports private. Never force a sleeping drive awake or edit a snapshot to appear fresh.

## Switch and recover

1. Before switching either producer, record actual paths, `sha256sum`, `stat`, `systemctl cat`, `systemctl show`, enabled and active states, timer schedule, linger, runtime, group and socket. Save both reader reports and the current socket response. Retain verified old binaries, units, drop-ins, tmpfiles rules, private config backups and the last complete snapshot with metadata in a root-only recovery directory. Record its path. Check old digests against the prior trusted release. Leave absent and disabled components alone.
2. Stage a root-owned replacement alongside the real executable using a fresh temporary name. For example, `next=$(sudo mktemp "${agent}.XXXXXXXX")` then `sudo install -o root -g root -m 0755 "$status" "$next"`. Before stopping anything run `sudo -u "$owner" -H "$next" version` and `sudo -u "$owner" -H "$next" check --user "$owner"` with the existing config. Confirm version and effective settings. Never run `uninstall` during upgrades.
3. Stop only `motd-status-agent.service`, confirm inactive, then `sudo mv -T "$next" "$agent"`. Preserve its unit, config and access settings. Start only if previously active. Repeat owner, reader and both client checks before changing another component.
4. For an enrolled collector stop only its timer, let any current service run finish and retain its completed snapshot. Use the same adjacent temporary file and rename procedure with `$drive` and `$collector`, and for each reviewed unit at its recorded path with mode 0644. Reload systemd. Restore the prior timer activation and enablement independently. Observe the next scheduled run or one approved manual service start, then repeat snapshot and reader checks. Never overlap polling owners.
5. On failure stop the affected service or pause its timer and wait for collection to finish. Restore verified prior files with the same adjacent replacement method and original ownership and modes. Restore any changed configuration, units and drop-ins; reload systemd and restore recorded enabled and active states. Keep the last complete genuine snapshot and timestamp. Repeat that component's checks. If recovery fails leave it stopped, report the failing command and retained paths, and resolve the failure before retrying.

## Retire independently

First remove `system.container_status` or set `system.drive_health` to false as applicable in each client. Validate both clients. Back up any configuration you need.

- Status: `sudo "$agent" uninstall --user "$owner"` with the original `--config PATH` if custom. This stops and disables the service and removes its unit, tmpfiles rule, owned socket and **selected config**. Repeating removal tolerates missing owned files. Remove the binary separately once rollback is no longer needed. Leave workloads, Podman, memberships, linger and the drive timer intact.
- Drives: `sudo systemctl disable --now motd-drive-health.timer`, wait for the service to finish, then `sudo rm -- "$units/motd-drive-health.timer" "$units/motd-drive-health.service" "$collector"` for the standard installation and `sudo systemctl daemon-reload`. Retain `/etc/motd-drive-health/config.json` and `/var/lib/motd-drive-health/status.json` for explicit retention review. Confirm the timer is absent and status still works.
