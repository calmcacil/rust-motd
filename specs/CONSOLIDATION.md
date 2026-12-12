# Linux 1.0 consolidation contract

The [CLI suite](linux-parity/PRODUCT.md) and [producer suite](agent/linux-parity/PRODUCT.md) retain separate namespaces (`cli:P20`, `agent:P13`) and [CLI](linux-parity/BASELINE.md) and [producer](agent/linux-parity/BASELINE.md) Go references. This contract supersedes only conflicting layout, release and packaging instructions. Both verification matrices and [staged approvals](linux-parity/ROLLOUT.md) apply.

## Source and rights

The reviewed starting points were CLI `2b2a336` and agent `8f3bf2d`. The last separate CLI revision is `5ba13e79b60d5188ef7f78a25b99a56d4aedc49a` (plan, activation hold and native header, logins and traffic). Import agent `b80f0d6a685427e9d931ae407ac5821a157bbb61` (user bus and opt-in traffic) as a second parent without squashing. Either exact revision can be checked out separately for source recovery. Neither project has a prior release tag. The imported history has no workflow files; review of historical paths and credential patterns found no private material.

Calmcacil licensed the consolidated CLI, producers, shared protocol and systemd units under [MIT](../LICENSE). The [producer notice](../docs/agent/COPYRIGHT) records the origins of the Rust code and the Calmcacil-authored units from `thewildhive/motd-status-agent` v0.4.1. Preserve the separate BSD-3-Clause notice for the CLI's FIGlet fonts. Include the full license file in every Debian package and in release notes for standalone downloads. No Go executables, sources or signing keys are shipped.

## Delivery

One virtual workspace, shared version, root changelog and `calmcacil/rust-motd` tag. The private protocol library has no runtime or transport. No command implicitly installs another. A single independently pinned Rust Ed25519 key authenticates three disjoint manifests: two CLI binaries, four CLI archives/packages, and ten collector payloads (four binaries, two standalone units, four packages). With three detached signatures this is exactly 22 assets. Prior Go and standalone publishers retain their original verification policies. Never import their trust. Each unified version requires six packages across two architectures; the APT archive has a separate OpenPGP signer.

## Migration checklist

- Establish trust, inventory command resolution, package ownership, active processes, units and overrides, reader access, configuration, linger and timer state. Back up original bytes and metadata privately.
- Select each component independently. Only the CLI conflicts with `go-motd`; the producers have no assumed legacy package names. Refuse shadowed or ambiguous ownership. Fresh installs never activate collectors.
- Stop the selected old owner before switching. Preserve inactive states; only an already running package-managed agent may restart during upgrade. Never start a drive probe from a maintainer script. Preserve inventory, snapshot, groups, linger and configuration on package removal.
- Verify both clients with one listener and one polling owner. Restore exact saved files and manager state on failure. See [operator instructions](../docs/INSTALL.md).
- For Linux 1.0 the [owner's acceptance of the combined candidate](../docs/READINESS.md) supersedes the outstanding local verification prerequisites in both suites. Native amd64 compilation is required in CI alongside arm64. Validation, publication, APT deployment, real-host migration and old repository archival require separate decisions.
