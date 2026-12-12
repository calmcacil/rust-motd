# Go producer compatibility baseline for Linux 1.0.x

The [stable producer contract](PRODUCT.md) records current behavior. The historical reference is [thewildhive/motd-status-agent v0.4.1](https://github.com/thewildhive/motd-status-agent/releases/tag/v0.4.1), published 2026-11-28. Its tag and upstream HEAD both resolved to [ca7f389b159c1831ad87c537fb9c18a88a0d2870](https://github.com/thewildhive/motd-status-agent/tree/ca7f389b159c1831ad87c537fb9c18a88a0d2870) at review. Compare against the published binaries and units first; use that exact source to explain behavior. No sibling checkout, rebuilt binary, moving branch or unreleased change defines parity. Re-pinning requires review of the release diff and affected gates.

## Recorded evidence

- All eight downloaded assets matched GitHub's SHA-256 digests. `checksums.txt` SHA-256: `b719333419b23cbc2ae84aa0099cf564c55e0eeea69502eb634e3e99ccf3039d`. `checksums.txt.sig`: `856c79dca0d07089f6927345df7e3bfc5535d1e67314079bd37ddb9ef5419a84`.
- `sha256sum -c checksums.txt` returned `OK` for both `motd-status-agent-linux-{amd64,arm64}` and `motd-drive-health-linux-{amd64,arm64}` plus `motd-drive-health.service` and `.timer`. Both units matched tagged `contrib/` byte for byte. Digest agreement does not authenticate the signer; obtain the maintainer key independently before trusted deployment.
- Native arm64: `motd-status-agent-linux-arm64 version` printed `v0.4.1` (0); `install -h` listed config, group, linger, socket and user, ending `flag: help requested` (1); `motd-drive-health-linux-arm64 --help` printed `usage: motd-drive-health` (2). No privileged operation performed. These observations do not satisfy implementation gates.

## Compatibility decisions

| Area | Binding interpretation |
| --- | --- |
| Distribution | The published manifest includes both collectors and both drive units. The default Go build target is not the release inventory. Rust builds and distributes both in the shared release. |
| Lifecycle | Use the system service running as the workload user. The tagged installer writes a tmpfiles rule for `/run/motd-status` even with a custom socket. Preserve that rule; document separate parent provisioning for other volatile paths. Installation verification includes an operator query, beyond `enable --now`. Use binary replacement for upgrades, not rerunning install with defaults. Uninstall removes the selected config. |
| Discovery | Match the tagged parser, actual member lookup and normalization, including one-shots. The older product prose about incomplete helpers does not override the running binary. Do not infer online counts or extend scope. |
| Empty inventory | The published arm64 binary returned HTTP 200 with `workloads:null` for an empty directory. Both consumers rejected it in `check-config`. [NewStatus](https://github.com/thewildhive/motd-status-agent/blob/ca7f389b159c1831ad87c537fb9c18a88a0d2870/internal/protocol/protocol.go#L51-L58) copies a non-nil empty slice into nil. P13 and the upstream consumer contract specify `[]`. Rust deliberately emits `[]`. Both clients can then report zero workloads. This is an intentional difference from the Go release. |
| Requests | Enforce the published 8 KiB request budget. Record any parser-specific rejection differences at the boundary rather than assuming all invalid input reaches the JSON handler. |
| Consumers | [Rust MOTD P20-P23](https://github.com/calmcacil/rust-motd/blob/438471c212a329bc45a5de5da223ea421c75f18c/specs/linux-parity/PRODUCT.md#L72-L75) and [Go MOTD](https://github.com/thewildhive/go-motd/tree/a3f6e1b4f65f5879f1c575ee731880e0f828d6e5) are interoperability targets only. A client discrepancy is not permission to alter v1. |

Rust reads systemd user units over D-Bus and batches Podman inspection. The optional `X-Motd-Bandwidth: 1` extension adds monthly counters without changing ordinary requests. See the [request lifetime](TECH.md#request-lifetime-p09-p14) and [historical evidence](../../../docs/READINESS.md).

For an unexplained difference, preserve the input, sanitized outputs, versions and architecture. Block the affected gate until the Rust implementation matches or an explicit change is approved. Never silently regenerate expectations from Rust.
