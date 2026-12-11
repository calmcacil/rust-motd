# rust-motd-agent

Native Rust implementations of the Linux `motd-status-agent` and `motd-drive-health` commands. The status service runs as the rootless Podman owner. A separate opt-in daily collector publishes drive health without granting login users device access.

**1.0 candidate - release gates open.** See the [implementation report](IMPLEMENTATION_REPORT.md) for observed behavior and remaining host checks. Build both commands with `mise run build`. `target/debug/motd-status-agent version` prints `dev`.

See [installation and rollback](INSTALL.md), [maintainer instructions](MAINTAINERS.md), [product behavior](specs/linux-parity/PRODUCT.md), [Go baseline](specs/linux-parity/BASELINE.md), [implementation plan](specs/linux-parity/TECH.md), [verification gates](specs/linux-parity/VERIFICATION.md) and [rollout](specs/linux-parity/ROLLOUT.md).
