# Producer installation, upgrades and recovery

The [shared delivery contract](../../linux-parity/ROLLOUT.md#asset-inventory) covers both producers. They have no separate release, key or updater. Choose either or both; the CLI and the other producer can remain at a different compatible version. Use the [operator instructions](../../../docs/agent/INSTALL.md) for commands and [P01-P24](PRODUCT.md) for behavior.

## What installation changes

| Component | Package contents and dependencies | Explicit activation |
| --- | --- | --- |
| `rust-motd-agent` | `/usr/bin/motd-status-agent`, instructions and copyright. Depends on systemd, dbus-user-session, podman, curl and util-linux. Suggests vnstat. | Choose one non-root workload owner and an existing reader group. Run the agent's `install` as root. It generates the host-specific system service, tmpfiles rule and private owner configuration. Grant readers membership separately. |
| `rust-motd-drive-health` | `/usr/bin/motd-drive-health`, vendor service and timer under `/usr/lib/systemd/system`, instructions and copyright. Depends on systemd. Suggests smartmontools 7.3 or later because installation can introduce another polling service. | Confirm one polling owner, provision smartctl and a trusted inventory, then enable the timer. A manual service start is a real collection. |

Fresh package installs activate neither producer. CLI `system.container_status` and `system.drive_health` control reading only. Before enabling reports, check the socket as an intended reader and verify an actual snapshot's ownership, timestamp and rows. A valid workload list can be empty. A successful collector exit can contain unknown verdicts.

For standalone installations, verify the detached signature on `collector-checksums.txt` using independently trusted Rust release material. The manifest covers ten payloads. The standalone verifier takes the four raw producer binaries and two units alongside the manifest and signature. Use the selected architecture under `/usr/local/bin`; the standalone drive service points there. The packaged service changes that path to `/usr/bin`. The status unit is generated for the installed agent path in either case. Never transfer trust from a Go checksum or version line.

## Package ownership and state

[Maintainer scripts](../../../packaging/deb/ownership.sh) fail closed on ambiguous effective units, links, override directories, pending manager reloads or a running service whose executable cannot be matched. The status unit must be the generated file with config and socket markers and packaged `ExecStart`. Drive units must be vendor files. [Pre-installation](../../../packaging/deb/preinst.sh) also refuses local shadows in `/usr/local/bin` or `/usr/local/sbin`, linked targets and existing unmanaged binaries on initial install.

- **Upgrade or downgrade:** [reload systemd](../../../packaging/deb/postinst.sh) on a running system. Only a previously active packaged agent with a generated unit is restarted and checked for activity. Verify reader access after restart. An inactive agent stays inactive. No hook starts a probe or enables a timer.
- **Package removal:** [stop and disable](../../../packaging/deb/prerm.sh) only the managed agent or selected timer and its service. Keep generated agent files, access group, memberships, linger, inventories and snapshot. Reload the manager after removal.
- **Explicit retirement:** use agent `uninstall` while the command is still installed if its selected settings and generated files should be removed. Retire drive collection separately. Remove corresponding reader settings explicitly; a retained snapshot ages normally.

## Changing installation method or publisher

Record command resolution, package ownership, executable hashes and modes, effective units and overrides, active and enabled states separately, socket, owner, reader group, linger and timer schedule. Save settings, units, tmpfiles rule and verified rollback bytes privately. Stage and authenticate replacements off the live paths. Compare `motd-status-agent version` and `check` under the intended identity. The drive command has no version flag.

1. Stop only the selected old owner. For the collector pause the timer and wait for any run to finish. Preserve the last genuine snapshot.
2. For standalone-to-package migration, move verified unmanaged executables and conflicting units out of search paths and reload the manager before installation. For package-to-standalone, remove the package through its owner first. For a standalone upgrade replace the binary atomically at its established path and review unit changes.
3. Restore the selected configuration and effective paths. Restore enablement and activity independently. Do not reenroll an existing agent with defaults or run `uninstall` during a switch. Check reader access and compare terminal and JSON reports. For drives observe the next scheduled or an authorized manual run.
4. On failure restore the prior authenticated version or exact saved files and manager state. Recheck that component before proceeding. If recovery fails, keep it stopped and record the failed operation and retained paths privately. Never refresh a snapshot by changing its timestamp.

[Producer V03-V04 and V12-V14](VERIFICATION.md) cover these transitions. The [acceptance record](../../../docs/READINESS.md) distinguishes package observations from hardware and host-specific evidence.
