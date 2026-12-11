# rust-motd

`rust-motd` will replace `go-motd` on Linux. The installed command stays `motd` so existing login hooks, JSON consumers and configuration files keep working. The Rust package, signing keys and release channel are independent.

**Status: 1.0 specification only.** There is no Rust binary to install yet. The release targets are Linux amd64 and arm64. Other operating systems are deferred.

Start with the [compatibility baseline](specs/linux-parity/BASELINE.md). It records the two Go sources, observed behavior and decisions where they differ. GitHub Actions activation is deferred until implementation and local verification are complete.
