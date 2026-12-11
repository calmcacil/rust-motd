# Linux 1.0 delivery and recovery

## Gates

1. Approve the spec and pinned upstream release before implementation. Keep GitHub Actions inactive: no workflow files in `.github/workflows/` during implementation. Do not create tags, configure repository secrets or publish artifacts at this stage.
2. Complete [V01-V14](VERIFICATION.md) locally or on approved disposable native hosts. Review the implementation report, source revision, dependency audit, build provenance and verification evidence. Document supported host prerequisites, version checks, installation, reader setup, removal and recovery in `INSTALL.md`.
3. After approval of activation, introduce validation alone. Require a clean run on the reviewed revision before enabling release preparation. Publishing requires separate owner approval and trusted signing material. Keep the agent independent of Rust MOTD's tags, APT repository and keys. Upstream ships standalone assets; distribution packages are deferred.

## Planned GitHub Actions

| Workflow | Trigger and access | Work and stop conditions |
| --- | --- | --- |
| Validate | Pull requests, pushes to main, manual rerun. Read-only contents, no secrets. Cancel superseded branch runs. | Pin actions by full commit and tools by version. Check formatting, lint, lockfile, advisories, licenses and workflow syntax. Build both locked release targets on native runners; record architecture, linkage, command version and help exits. Validate units and stage unsigned inventory. Upload short-lived evidence by commit and target. No device or deployment access. |
| Prepare | Manual dispatch on protected main after green validation. Only the release-preparation job can write its branch and open a review request. | Derive next version and changelog from reviewed changes. Reject existing versions and dirty version metadata. Review release notes, compatibility, upstream pin, native evidence and migration instructions. No tagging from a pull request. |
| Publish | Approved stable `vX.Y.Z` tag on reviewed main history, serialized per version, no cancellation. | Verify tag, source, manifest version and matching validation run. Rebuild both architectures from that revision without secrets. Assemble inventory in a clean job, reject extras, duplicates and mismatched digests. Sign only in a protected environment. Grant release write permission only to the final job. Stage a draft, download and verify every artifact before approved publication. Never overwrite a public version. |

## Artifact and trust contract

- Preserve `motd-status-agent-linux-amd64`, `motd-status-agent-linux-arm64`, `motd-drive-health-linux-amd64`, `motd-drive-health-linux-arm64`, `motd-drive-health.service` and `motd-drive-health.timer`. Bind those six filenames in sorted `checksums.txt` with lowercase SHA-256, two spaces and LF. Include detached Ed25519 `checksums.txt.sig`. Record source SHA, target, compiler and provenance in release evidence.
- Distribute the Rust publisher's public key and fingerprint independently before first use. Keep its private key in the signing environment only. Never reuse or claim the upstream key. Verify signature before hashes, then verify the chosen architecture, paths and unit contents. Missing trusted key blocks deployment. No APT credentials are required.
- Failed builds or signing leave no public release. Discard an untrusted draft after review. For an exposed key suspend publication, notify operators through approved channels, establish a replacement fingerprint independently and issue a new signed version. Never move an existing tag.

## Operator cutover

1. Record current binary paths, hashes, owners, modes, config locations, units/drop-ins, runtime directory, linger, effective user/group, enabled/active states and timer schedule. Retain verified old assets and a private config backup. Capture current socket and MOTD reports. Stage new files outside live paths; verify `version` and `check` as the owner.
2. Stop only the status service. Replace its binary atomically at the existing path, retain its unit and config, start if previously active. Query the socket as an authorized user, then compare both clients. Never run `uninstall` as an upgrade step: it removes configuration.
3. For an enrolled collector pause its timer, let any active collection finish and preserve the last snapshot. Replace the binary and reviewed units, reload systemd and restore the prior timer state. Observe the next scheduled run or one approved manual invocation. Verify publication and unprivileged reads. Leave disabled or absent components disabled or absent.
4. On failure stop the affected component, restore prior verified files and manager state, then repeat its checks. Keep the last complete genuine observation; never rewrite its timestamp. If rollback fails leave that component stopped, record the exact failing step and give the operator the retained paths. Repair a published defect with a new patch release.
