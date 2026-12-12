# Rust MOTD Agent releases

The [shared delivery contract](../../specs/linux-parity/ROLLOUT.md) controls publication. Use the [unified release runbook](../RELEASE.md) and [producer lifecycle](../../specs/agent/linux-parity/ROLLOUT.md). The [Go baseline](../../specs/agent/linux-parity/BASELINE.md) records compatibility decisions only. Keep signing secrets out of this checkout.

## Build evidence

Use a clean reviewed checkout, Bash, GNU coreutils, grep, sed, diffutils, OpenSSL 3 and the tools pinned in `mise.toml`. On each native Linux builder provision the corresponding musl target and linker. From the root, record the clean status, source SHA, lock digest, compiler, target, builder identity, exact commands, results and artifact digests outside the staging directory:

```bash
export MISE_TRUSTED_CONFIG_PATHS=$PWD
git status --porcelain
git rev-parse HEAD
sha256sum Cargo.lock
mise exec -- rustc -vV
mise run format-check
mise run lint
mise run audit
mise exec -- shellcheck packaging/deb/*.sh packaging/*.sh
case $(uname -m) in
  x86_64) target=x86_64-unknown-linux-musl; mise run build-linux-amd64 ;;
  aarch64) target=aarch64-unknown-linux-musl; mise run build-linux-arm64 ;;
  *) exit 1 ;;
esac
bin=target/$target/release
file "$bin"/motd-{status-agent,drive-health}
sha256sum "$bin"/motd-{status-agent,drive-health}
"$bin/motd-status-agent" version
```

Stop on any failure. Require native `version` output to match the selected workspace version prefixed with `v`. The collector has no version command. Review linkage, licenses, advisories, unit semantics and every [verification gate](../../specs/agent/linux-parity/VERIFICATION.md); record blocked evidence explicitly. Transfer both pairs into their original target paths in one clean assembly checkout at the same revision and compare against builder digests. Never give builders signing credentials.

## Local V13 rehearsal

Follow the root runbook twice with independent clean build trees at the same epoch. Run the [standalone verifier](INSTALL.md) on the collector subset and the full verifier on all 22 assets. Compare each packaged producer to the corresponding raw binary and the packaged service to the standalone service with just its executable path changed. Inspect both effective units. Verify the archive and collector signatures before indexing packages.

Check changed bytes, missing or extra assets, a wrong key, a mismatched architecture and a duplicate manifest row re-signed with the disposable key. Resume a partial local draft, then confirm a conflicting draft remains untouched. Preserve evidence privately and discard rehearsal keys. There were no independent Rust agent releases before consolidation. For pre-consolidation source recovery, use the original `b80f0d6` checkout and its own instructions and verification policy.
