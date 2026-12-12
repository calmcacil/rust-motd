# rust-motd-agent

Native Rust implementations of the Linux `motd-status-agent` and `motd-drive-health` commands. The status service runs as the rootless Podman owner. A separate opt-in daily collector publishes drive health without granting login users device access.

Both commands ship with [stable Linux 1.0.x](../../specs/CONSOLIDATION.md) and can be installed independently. See [release evidence](../READINESS.md) for observed results. Build both commands with `mise run build`. `target/debug/motd-status-agent version` prints `dev`.

The [standalone installation example](INSTALL.md#verify-standalone-files-before-installing) pins `v1.0.0`. For 1.0.1 use `tag=v1.0.1`, the matching source and downloads, and expect `motd-status-agent version` to print `v1.0.1`.

Workload reports use the owner's systemd user bus and batched Podman inspection. `systemctl` remains an administrative prerequisite. To include monthly traffic in terminal reports, make `/usr/bin/vnstat` and its database readable by the workload owner. The Rust CLI requests the optional `bandwidth.interfaces` field with `X-Motd-Bandwidth: 1` on `GET /v1/status`. Ordinary requests retain the original v1 response. No traffic data is required for workload monitoring.

See [installation and rollback](INSTALL.md), [maintainer instructions](MAINTAINERS.md), [product behavior](../../specs/agent/linux-parity/PRODUCT.md), [Go baseline](../../specs/agent/linux-parity/BASELINE.md), [implementation](../../specs/agent/linux-parity/TECH.md), [verification gates](../../specs/agent/linux-parity/VERIFICATION.md) and [service lifecycle](../../specs/agent/linux-parity/ROLLOUT.md).
