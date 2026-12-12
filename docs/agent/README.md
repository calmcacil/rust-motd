# rust-motd-agent

Native Rust implementations of the Linux `motd-status-agent` and `motd-drive-health` commands. The status service runs as the rootless Podman owner. A separate opt-in daily collector publishes drive health without granting login users device access.

**1.0 candidate - release gates open.** See the [implementation report](IMPLEMENTATION_REPORT.md) for observed behavior and remaining host checks. Build both commands with `mise run build`. `target/debug/motd-status-agent version` prints `dev`.

Workload reports use the owner's systemd user bus and batched Podman inspection. `systemctl` remains an administrative prerequisite. To include monthly traffic in terminal reports, make `/usr/bin/vnstat` and its database readable by the workload owner. The Rust CLI requests the optional `bandwidth.interfaces` field with `X-Motd-Bandwidth: 1` on `GET /v1/status`. Ordinary requests retain the original v1 response. No traffic data is required for workload monitoring.

See [installation and rollback](INSTALL.md), [maintainer instructions](MAINTAINERS.md), [product behavior](../../specs/agent/linux-parity/PRODUCT.md), [Go baseline](../../specs/agent/linux-parity/BASELINE.md), [implementation plan](../../specs/agent/linux-parity/TECH.md), [verification gates](../../specs/agent/linux-parity/VERIFICATION.md) and [rollout](../../specs/agent/linux-parity/ROLLOUT.md).
