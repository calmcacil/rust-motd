# rust-motd

`rust-motd` will replace `go-motd` on Linux. The installed command stays `motd` so existing login hooks, JSON consumers and configuration files keep working. The Rust package, signing keys and release channel are independent.

**Status: 1.0 specification only.** There is no Rust binary to install yet. The release targets are Linux amd64 and arm64. Other operating systems are deferred.

## 1.0 specification

- [Product contract](specs/linux-parity/PRODUCT.md) - CLI, configuration, terminal and JSON behavior, integrations, installation and rollback.
- [Compatibility baseline](specs/linux-parity/BASELINE.md) - pinned Go sources, observed behavior and conflict decisions.
- [Technical plan](specs/linux-parity/TECH.md) - Rust architecture, protocols, build targets and parallel work assignments.
- [Verification matrix](specs/linux-parity/VERIFICATION.md) - real-command evidence required for parity on both architectures.
- [GitHub Actions rollout](specs/linux-parity/ROLLOUT.md) - staged CI activation, signed releases, APT publishing and recovery.

GitHub Actions activation is deferred until implementation and local verification are complete.
