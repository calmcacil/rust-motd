# rust-motd 1.0.x: stable Linux specification

`rust-motd` produces one login report for a Linux user. It works with no configuration, no background service and no elevated privileges. Operators can add workload status, monthly network usage, drive health and media counts without granting login users access to a container runtime or physical devices.

This is the entry point for the stable contract. The current published baseline is [v1.0.1](https://github.com/calmcacil/rust-motd/releases/tag/v1.0.1). [v1.0.0](https://github.com/calmcacil/rust-motd/releases/tag/v1.0.0) remains available for rollback. The [changelog](../CHANGELOG.md) tracks changes to shipped builds. The release procedures below follow protected `main` and can evolve independently of those builds.

## Where to look

| Question | Contract | Implementation and evidence |
| --- | --- | --- |
| What can a login script, user or JSON reader rely on? | [CLI P01-P33](linux-parity/PRODUCT.md) | [Report pipeline](linux-parity/TECH.md) and [CLI V01-V14](linux-parity/VERIFICATION.md) |
| How are workloads and drives observed? | [Producer P01-P24](agent/linux-parity/PRODUCT.md) | [Service and collector](agent/linux-parity/TECH.md) and [producer V01-V14](agent/linux-parity/VERIFICATION.md) |
| How do I install, upgrade or reverse a switch? | [CLI installation](../docs/INSTALL.md) and [producer lifecycle](agent/linux-parity/ROLLOUT.md) | [Producer installation](../docs/agent/INSTALL.md) |
| What authorizes a release and gets it to APT? | [Delivery contract](linux-parity/ROLLOUT.md) | [Maintainer runbook](../docs/RELEASE.md) and [release evidence](../docs/READINESS.md) |

Use qualified IDs such as `cli:P20` and `agent:P13` when a change spans components. The two `linux-parity` paths and their IDs are stable references. The [CLI](linux-parity/BASELINE.md) and [producer](agent/linux-parity/BASELINE.md) baselines explain compatibility decisions. They describe the original Go programs, not a dependency on current upstream behavior. Historical port plans and uncompleted observations do not override these contracts.

## Components and boundaries

Linux amd64 and arm64 share one [Cargo workspace](../Cargo.toml), lockfile, version, changelog, release PR and immutable tag. The three packages are independently installable in any combination. A shared version does not require a coordinated upgrade of every host or component.

| Debian package | Command | Authority and lifetime |
| --- | --- | --- |
| `rust-motd` | `motd` | Runs once as the caller. Reads settings, Linux facts and selected sources. Only explicit commands edit settings or update a standalone CLI. |
| `rust-motd-agent` | `motd-status-agent` | An optional system service runs as one rootless Podman owner. Authorized local readers get a fresh v1 document per request. |
| `rust-motd-drive-health` | `motd-drive-health` | A separately enabled root one-shot reads a fixed inventory and publishes a sanitized v1 file. It never listens for requests. |

The private [protocol library](../protocol/src/lib.rs) defines shared wire values. It has no process, transport, package or release channel of its own. The CLI never controls workloads, initiates a disk probe or installs either producer. The agent does not need the drive collector, and the collector does not need the agent. No Go runtime, external FIGlet program or network-accessible management endpoint is required.

## Stable compatibility rules

- Preserve `motd` command resolution, flags, exit channels, config discovery, terminal layout and the compact JSON projection. The Rust-only `header` section must be omitted from files also consumed by Go. A missing optional source must not prevent login.
- Keep the socket and snapshot independent. A missing socket omits containers; a valid empty inventory yields zero counts in JSON. An enabled but unreadable drive snapshot reports `unavailable`; valid old data reports `stale`. Neither condition is evidence of a healthy system.
- Preserve both v1 formats across mixed installations. Ordinary socket requests carry only workload data. A terminal client may opt into monthly traffic on the same request. Unknown workload fields are extensible; drive documents have a closed schema. Never interpret `null` as an observed empty workload list.
- Keep user settings, reader access, service ownership, linger, timer state and previous working bytes across upgrades. Only an administrator enrolls a producer. Maintain one listener per socket and one polling owner per device. Package removal and explicit agent `uninstall` have different data-retention rules.
- Keep Rust and Go update channels separate. Standalone Rust updates authenticate the CLI only. APT owns packaged executables. The archive independently authenticates its indexes and retains previously published package bytes, including older versions.

## Maintenance

All changes reach `main` through a current PR with the GitHub Actions `Required` check. A nonbreaking `docs:` change runs normal CI without proposing a version. A release needs owner review of the exact release PR head, then approval to sign and publish. The signed GitHub release and availability through APT are separate observations; check both.

## Source and rights

The last separate CLI revision was `5ba13e79b60d5188ef7f78a25b99a56d4aedc49a`. The agent port through `b80f0d6a685427e9d931ae407ac5821a157bbb61` was imported without squashing. Both histories are recoverable here. The deleted `rust-motd-agent` source repository never published a release; the package of the same name is part of this project.

The CLI, producers, protocol and systemd units are [MIT licensed](../LICENSE). Keep the [producer attribution](../docs/agent/COPYRIGHT) and [BSD-3-Clause font notices](../motd/assets/figlet/README.md). Each package carries the license, and standalone releases include it in their notes. No Go executable or Go signing key ships with Rust.
