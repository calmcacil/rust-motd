# rust-motd

`rust-motd` is a native Linux login report for amd64 and arm64. It uses the `motd` command, JSON settings and report format of `go-motd`. The Rust package, signing keys and release channel are independent.

**1.0 candidate:** build from source while verification is in progress. Signed downloads and APT distribution are pending.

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

Use `-services plex,jellyfin,sonarr,radarr,seerr` to select media families. Use HTTPS outside loopback and install your CA certificates in the system trust store. `-d` writes diagnostics to stderr. Set `NO_COLOR=1` or pass `-no-color` to suppress ANSI styling. The optional `figlet`, `who` and `vnstat` helpers are resolved only in system directories.

## Build static binaries

```sh
mise exec -- rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
mise run build-linux-arm64
mise run build-linux-amd64
```

Each executable is in `target/<triple>/release/motd`. Run `mise run format-check`, `mise run lint`, `mise run audit` and `mise run workflow-lint` separately. See [installation and rollback](docs/INSTALL.md) and [release rehearsal](docs/RELEASE.md) before switching installations.

## 1.0 specification

- [Product contract](specs/linux-parity/PRODUCT.md) - CLI, configuration, terminal and JSON behavior, integrations, installation and rollback.
- [Compatibility baseline](specs/linux-parity/BASELINE.md) - pinned Go sources, observed behavior and conflict decisions.
- [Technical plan](specs/linux-parity/TECH.md) - Rust architecture, protocols, build targets and parallel work assignments.
- [Verification matrix](specs/linux-parity/VERIFICATION.md) - real-command evidence required for parity on both architectures.
- [GitHub Actions rollout](specs/linux-parity/ROLLOUT.md) - staged CI activation, signed releases, APT publishing and recovery.

GitHub Actions and APT publication are deferred until after [agent consolidation](docs/plans/2026-12-12-agent-consolidation.md), verification of the combined build and separate activation approval.
