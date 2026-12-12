# Linux release operations

The [delivery contract](../specs/linux-parity/ROLLOUT.md) defines the release gates. After `Upload`, watch the APT jobs in the same `Publish Release` run. If APT fails, the GitHub release is already public. Fix the failure and dispatch the [APT workflow](../.github/workflows/apt-pages.yml) on `main` to rebuild the indexes. It also refreshes every Monday at 04:23 UTC.

One workspace version, release PR, changelog and tag cover every component. The updater remains CLI-only. A release needs two decisions:

1. **Approve the release PR.** Check the version, changelog, manifest and Cargo files. `calmcacil` must approve the exact head before merge. After main CI passes, the publisher checks that the merged tree matches the approved tree before tagging and starting both native builds.
2. **Approve `release-sign` to sign and publish.** Check the tag, commit and build summaries in the Publish Release run. This approval authorizes signing and automatic publication after verification. The upload job never receives the signing key.

| Manifest | Authenticated payloads |
| --- | --- |
| `checksums.txt` | Two raw CLI executables |
| `archive-checksums.txt` | Two CLI archives and two CLI packages |
| `collector-checksums.txt` | Four raw producers, standalone service and timer, four producer packages |

The [exact inventory](../specs/linux-parity/ROLLOUT.md) includes three detached Ed25519 signatures. The unified release history starts at `v1.0.0`. Verify any older Go download using that publisher's own policy. Preserve the original Rust agent source and historical preparation procedure at `b80f0d6`.

## Local rehearsal

Use an isolated checkout and private temporary storage. Requirements: Bash, Python 3.11+, OpenSSL 3, GNU coreutils, binutils, dpkg-dev, GnuPG and the pinned mise build tools. Supply a disposable Ed25519 PEM key file (0600) and its public PEM. Stage the public PEM at `release/public.pem` before building. Keep all private material outside the checkout and artifact directories.

```bash
version=1.0.1
export TZ=UTC
SOURCE_DATE_EPOCH=$(git show -s --format=%ct HEAD)
export SOURCE_DATE_EPOCH
tools/build-arch "$version" amd64 "$dist"
tools/build-arch "$version" arm64 "$dist"
SIGNING_KEY_FILE="$private_pem" release/sign.sh "$version" "$dist"
release/verify-assets.sh "$version" "$dist" "$public_pem"
python3 -B release/publish.py resume-local "$version" "$dist" "$draft" "$public_pem"
```

Set `version` to the workspace version of the checkout and start with an empty `dist` directory. The signer requires precisely the 16 payloads, checks the static ELF files and package contents without executing them, then produces three canonical manifests and three raw signatures. The signer accepts only a key **file**. Outside Actions, if the rollout PEM is absent, it derives the verification key from that file for disposable rehearsals. Always run the separate verifier with the independently supplied public key. In Actions, missing or different checked-in key material blocks signing.

For a partial upload, put a subset of the signed files in `draft` first. Existing names must match byte for byte; different bytes stop the operation before any addition. Compare both clean builds at the same epoch, record the 22 hashes, compiler, image, target and commit. Use separate directories for each run. Record any time-dependent OpenPGP metadata separately.

For APT, put only authenticated packages from all retained versions into `packages`, six packages per version across both architectures. Use a **separate** disposable OpenPGP key already imported into a private `GNUPGHOME`. Supply the independently recorded uppercase 40-hex primary fingerprint. The output must be new or empty.

```bash
APT_SIGNING_FINGERPRINT="$fingerprint" release/apt-index.sh "$packages" "$site"
gpgv --keyring "$(realpath "$site/rust-motd-archive-keyring.gpg")" "$site/dists/stable/InRelease"
```

The indexer authenticates both signatures and rechecks package and index hashes. Keep the previous complete tree until verification succeeds. Erase the temporary key storage after the rehearsal.

## Repository controls

1. **CI.** Keep read-only defaults, full SHA enforcement and the action allowlist. Review new pins and allow them before merging workflow updates. `LINUX_BUILD_IMAGE` pins the official multi-architecture Rust 1.100.1 trixie image by digest. `release/native-build.sh` verifies the architecture-specific mise binary, mounts it read-only and installs Zig from `mise.toml` as the runner UID. Staging checks both compiler versions and adds the native musl target. Only CI caches Cargo registry and target data by architecture, image digest and build inputs. Publishing builds from a fresh checkout with no CI cache. Confirm the `Required` check on both architectures. An unavailable runner blocks promotion.
2. **Preparation.** Use the existing Calm Package Releaser installation. Pin `RELEASE_APP_CLIENT_ID` and `RELEASE_APP_LOGIN` (`calm-package-releaser[bot]`). Store `RELEASE_APP_PRIVATE_KEY` only in the main-only `release-prepare` and `release-tag` environments. The App key spans installations; explicitly scope both tokens to `rust-motd`. Only preparation requests PR access. Only the App can create `v*` tags; a separate rule forbids updates and deletion without bypass. Verify the [public key fingerprint](INSTALL.md) independently. For an unsigned rehearsal dispatch `rehearse` on `main` with the approved full SHA and tag.
3. **Publication.** Keep `release-tag`, `release-sign` and `release-publish` restricted to `main`. Only `release-sign` requires owner review and holds `SIGNING_PRIVATE_KEY`. Keep `rehearsal` secret-free. `RELEASE_MODE=publish` enables the two decisions above; unset it to pause publication and rehearse only. The draft stays private until every downloaded byte and signature verifies.
4. **APT.** Restrict `apt-sign` and `github-pages` to `main`. Set `APT_SIGNING_FINGERPRINT` independently and store the armored signing subkey as `APT_SIGNING_KEY` only in `apt-sign`. Set `APT_MODE=refresh` for recurring publication; unset it to pause. Every refresh verifies the previous signed inventory and rebuilds from signed public release packages. Restore missing or changed files before retrying. A rehearsal or read-only recovery does not deploy. Escalate before validity falls below 14 days.
5. **Protected main.** Submit every change through a pull request, including administrator and automation changes. [Ruleset 29366992](https://github.com/calmcacil/rust-motd/rules/29366992) requires an up-to-date branch and the `Required` and `PR title` checks from GitHub Actions. Title edits and draft transitions only rerun the lightweight metadata workflow. It blocks force pushes and deletion and has no bypass actors. Release PRs also need an approving review on the exact head before rehearsal and merge.

For each decision record actor, approved SHA, run IDs, tag, release URL, fingerprints, hashes and previous known-good version. A dispatch does not replace approval. Run `mise run workflow-lint` for actionlint and offline zizmor. Each `workflow_run` trigger requires trusted main code and independent source validation; never consume the triggering run's checkout or artifacts.

## Client and recovery checks

After deployment, independently compare the published OpenPGP fingerprint with the keyring's primary fingerprint. Install the verified keyring at `/etc/apt/keyrings/rust-motd-archive-keyring.gpg` and use this source:

```text
deb [signed-by=/etc/apt/keyrings/rust-motd-archive-keyring.gpg] https://calmcacil.github.io/rust-motd/ stable main
```

On disposable clients of each architecture, run an authenticated `apt-get update`, inspect `apt-cache policy rust-motd rust-motd-agent rust-motd-drive-health`, select an older retained `rust-motd=X.Y.Z-1` when available, then install latest and inspect `motd -v`. Retry after Pages propagation errors with authentication enabled.

For a partial draft, dispatch `recover` with the exact original SHA and existing tag. Rebuild with identical inputs. An already public version is verified read-only. Never replace mismatched bytes or move a tag; abandon the failed version and release a higher correction if necessary. Pause failed promotions, preserve the previous APT deployment and roll back clients explicitly. Keep historical release verification keys at `release/keys/vX.Y.Z.pem` before rotating; distribute bridge trust and APT keyring changes through authenticated channels. For compromise, stop publication and reestablish trust out of band.
