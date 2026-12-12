# Rust MOTD Agent releases

Local preparation only. [Rollout](../../specs/agent/linux-parity/ROLLOUT.md) controls approvals. Keep workflows inactive, tags absent and signing secrets out of this checkout. The [Go v0.4.1 baseline](../../specs/agent/linux-parity/BASELINE.md) defines behavior, not publisher trust. This project owns its version, Ed25519 key and standalone assets independently of Go and Rust MOTD. No APT credentials or packages.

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
mise exec -- shellcheck packaging/release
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

Stop on any failure. Require native `v1.0.0` and matching workspace version for this revision. The collector has no version command. Review linkage, licenses, advisories, unit semantics and every [verification gate](../../specs/agent/linux-parity/VERIFICATION.md); record blocked evidence explicitly. Transfer both pairs into their original target paths in one clean assembly checkout at the same revision and compare against builder digests. Never give builders signing credentials.

## Local V13 rehearsal

From that root use a private scratch directory on a trusted filesystem. Keep the key, evidence and checkout outside the eight-asset bundle. Run each command separately and stop on unexpected results.

```bash
export MISE_TRUSTED_CONFIG_PATHS=$PWD
work=$(mktemp -d)
bundle=$work/release
tag=v1.0.0
mise exec -- packaging/release stage "$tag" "$bundle"
cat "$bundle/checksums.txt"
openssl genpkey -algorithm ED25519 -out "$work/disposable.pem"
openssl pkey -in "$work/disposable.pem" -pubout -out "$work/public.pem"
mise exec -- packaging/release sign "$tag" "$bundle" "$work/disposable.pem"
mise exec -- packaging/release verify "$tag" "$bundle" "$work/public.pem"
```

`stage` requires a new directory. Compare its six rows against the reviewed build and unit digests before signing. `sign` accepts only the unsigned seven files. `verify` needs just the reviewed `packaging/release`, `Cargo.toml`, `contrib/`, public key and downloaded directory. It checks the raw detached signature before regenerating the byte-exact sorted manifest from fixed names, then checks ELF headers, embedded version text and unit equality. Text presence is only a cross-build sanity check; native version output bound to the builder digest is authoritative. Neither step runs artifacts. Discard failed staging directories and start fresh.

Exercise the failure paths individually. Each `verify` below must exit nonzero. Use only the disposable key to authenticate the malformed duplicate manifest so rejection demonstrates coverage independently of signature failure.

```bash
cp -r "$bundle" "$work/changed"
printf x >> "$work/changed/motd-drive-health-linux-arm64"
mise exec -- packaging/release verify "$tag" "$work/changed" "$work/public.pem"

openssl genpkey -algorithm ED25519 -out "$work/other.pem"
openssl pkey -in "$work/other.pem" -pubout -out "$work/other.pub"
mise exec -- packaging/release verify "$tag" "$bundle" "$work/other.pub"

cp -r "$bundle" "$work/missing"
mv "$work/missing/motd-drive-health.timer" "$work/held.timer"
mise exec -- packaging/release verify "$tag" "$work/missing" "$work/public.pem"

cp -r "$bundle" "$work/duplicate"
head -n1 "$bundle/checksums.txt" >> "$work/duplicate/checksums.txt"
openssl pkeyutl -sign -rawin -inkey "$work/disposable.pem" -in "$work/duplicate/checksums.txt" -out "$work/duplicate/checksums.txt.sig"
mise exec -- packaging/release verify "$tag" "$work/duplicate" "$work/public.pem"

mise exec -- packaging/release verify v1.0.1 "$bundle" "$work/public.pem"
```

Retain sanitized logs and digests only. Dispose of the scratch keys after rehearsal. Never distribute a rehearsal key as publisher identity.

## Publication gate and recovery

After separate activation approval, enable read-only validation first. Require green evidence at the exact reviewed main revision before release preparation. Review changelog, upstream pin, migration notes and clean version metadata. Reject an existing version or mismatched stable tag. Publication requires explicit owner approval, a protected signer and a fresh build without secrets. Independently distribute the Rust public PEM and SHA-256 fingerprint of its DER SubjectPublicKeyInfo before use. Match the fingerprint as in [INSTALL.md](INSTALL.md). Sign only reviewed digests; keep release write access in the final job alone.

Check draft asset names for duplicates before downloading into a new empty directory. Compare all eight downloads to staged digests and run `verify` with the independent key. Block publication on any mismatch, missing gate or failed build/signature. Quarantine an untrusted draft for review. Never replace public assets or move tags; issue a new patch version. On key exposure suspend publication, notify operators through approved channels, establish a replacement fingerprint independently and issue a newly signed version. Operators should use the retained verified installation until trust is restored.
