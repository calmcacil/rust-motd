# rust-motd

`rust-motd` is a native Linux login report for amd64 and arm64. It uses the `motd` command, JSON settings and report format of `go-motd`. The Rust package, signing keys and release channel are independent.

Install from the [signed APT repository](docs/INSTALL.md#apt-repository) on Debian and Ubuntu, or [verify and install](docs/INSTALL.md#verify-a-release) the [latest stable downloads](https://github.com/calmcacil/rust-motd/releases/latest).

## Components

| Package | Command | When to install |
| --- | --- | --- |
| `rust-motd` | `motd` | Login reports, configuration and updates. Works alone. |
| `rust-motd-agent` | `motd-status-agent` | Rootless Podman workload status over a local socket. |
| `rust-motd-drive-health` | `motd-drive-health` | Daily SMART/NVMe snapshots via an opt-in systemd timer. |

Choose each independently. Both producers work with Go clients; `motd` also reads Go producers. See [agent setup](docs/agent/INSTALL.md) before activating a service.

The CLI, status agent, drive-health collector, shared protocol and systemd units are [MIT licensed](LICENSE). The bundled FIGlet fonts retain their BSD-3-Clause terms.

## Run locally

From a reviewed checkout with mise and a Linux C toolchain:

```sh
mise install
mise run build
bin/motd -no-config
bin/motd -no-config -json
bin/motd -h
```

Without `-no-config`, the first existing file wins: `~/.config/motd/config.json`, then `/opt/motd/config.json`. Both are optional. Run `bin/motd check-config` to inspect settings or `bin/motd configure -config PATH` to edit a specific file. See [the sample](config.json.sample) and [YAML migration](MIGRATE_v2.md).

Use `-services plex,jellyfin,sonarr,radarr,seerr` to select media families. Use HTTPS outside loopback and install your CA certificates in the system trust store. `-d` writes diagnostics to stderr. Set `NO_COLOR=1` or pass `-no-color` to suppress ANSI styling.

## Terminal settings

The hostname banner uses embedded [FIGlet fonts](motd/assets/figlet/README.md). These are the defaults:

```json
{
  "header": { "style": "figlet", "font": "standard", "rainbow": true }
}
```

Choose `standard`, `small`, `slant` or `big`. Set `rainbow` to `false` for an uncolored banner, or change `style` to `box`, `plain` or `none`. Omit `header` if Go also reads the file.

The CLI counts distinct logged-in users through logind over D-Bus. With `system.container_status` configured, the same Unix socket request also asks the [Rust agent](docs/agent/README.md) for monthly vnStat counters. `system.network.interface` selects the interface. If these sources are unavailable, the CLI tries local `who` or `vnstat` in system directories. JSON reports skip these terminal-only lookups.

## Build static binaries

```sh
mise exec -- rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
mise run build-linux-arm64
mise run build-linux-amd64
```

All three commands are in `target/<triple>/release/` (`bin/` for development). Run `mise run format-check`, `mise run lint`, `mise run audit` and `mise run workflow-lint` separately. See [installation and rollback](docs/INSTALL.md) and [release rehearsal](docs/RELEASE.md) before switching installations.

## Stable Linux 1.0.x specification

Start with the [core specification](specs/CONSOLIDATION.md) for component boundaries, compatibility and ownership.

- [CLI behavior](specs/linux-parity/PRODUCT.md) and [implementation](specs/linux-parity/TECH.md): commands, settings, report formats, data sources and updates.
- [Producer behavior](specs/agent/linux-parity/PRODUCT.md) and [implementation](specs/agent/linux-parity/TECH.md): workload socket, monthly traffic and drive snapshots.
- [Producer lifecycle](specs/agent/linux-parity/ROLLOUT.md): installation, activation, migration and recovery.
- [Delivery](specs/linux-parity/ROLLOUT.md): protected merges, release decisions, signed assets and APT refresh.
- [Acceptance and release evidence](docs/READINESS.md): observed results and the original verification scope.

[CI](.github/workflows/ci.yml) builds native amd64 and arm64 packages. CI artifacts are unsigned. [Release Please](.github/workflows/release.yml) prepares release PRs. See the [release runbook](docs/RELEASE.md) for signing, publication and APT setup.
