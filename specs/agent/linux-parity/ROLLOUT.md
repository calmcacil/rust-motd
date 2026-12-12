# Linux 1.0 delivery and recovery

## Gates

1. Approve the spec and pinned upstream release before implementation. Keep GitHub Actions inactive: no workflow files in `.github/workflows/` during implementation. Do not create tags, configure repository secrets or publish artifacts at this stage.
2. Review [V01-V14](VERIFICATION.md), the implementation report, source revision, dependency audit and build provenance. The [Linux 1.0 acceptance decision](../../../docs/READINESS.md) waives remaining local cases and moves native amd64 compilation to CI. Document supported host prerequisites, version checks, installation, reader setup, removal and recovery in `INSTALL.md`.
3. After approval of activation, introduce validation alone. Require a clean run on the reviewed revision before enabling release preparation. Publishing requires separate owner approval and trusted signing material. Use the [shared Linux rollout](../../linux-parity/ROLLOUT.md) for CI, release preparation, publication, separate APT trust and recovery. Both verification matrices apply. Deployment, real host migration and archival require separate approvals.

## Artifact and trust contract

The [combined inventory](../../CONSOLIDATION.md) binds both standalone producer pairs, standalone service and timer, and four producer packages in `collector-checksums.txt` with a raw Ed25519 signature. Verify the unified publisher fingerprint independently. Do not inherit trust from Go. Install packages independently, keep activation explicit and retain operator state on package removal. Explicit agent `uninstall` remains a separate destructive operation. See [operator instructions](../../../docs/agent/INSTALL.md).

## Operator cutover

1. Record current binary paths, hashes, owners, modes, config locations, units/drop-ins, runtime directory, linger, effective user/group, enabled/active states and timer schedule. Retain verified old assets and a private config backup. Capture current socket and MOTD reports. Stage new files outside live paths; verify `version` and `check` as the owner.
2. Stop only the status service. Replace its binary atomically at the existing path, retain its unit and config, start if previously active. Query the socket as an authorized user, then compare both clients. Never run `uninstall` as an upgrade step: it removes configuration.
3. For an enrolled collector pause its timer, let any active collection finish and preserve the last snapshot. Replace the binary and reviewed units, reload systemd and restore the prior timer state. Observe the next scheduled run or one approved manual invocation. Verify publication and unprivileged reads. Leave disabled or absent components disabled or absent.
4. On failure stop the affected component, restore prior verified files and manager state, then repeat its checks. Keep the last complete genuine observation; never rewrite its timestamp. If rollback fails leave that component stopped, record the exact failing step and give the operator the retained paths. Repair a published defect with a new patch release.
