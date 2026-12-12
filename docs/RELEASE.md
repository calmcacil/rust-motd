# Linux release operations

The [rollout contract](../specs/linux-parity/ROLLOUT.md) controls activation. The files under `release/workflows/` and `release/dependabot.yml.in` are inert. Record the workflow inventory and repository Actions switch separately.

The [Linux 1.0 acceptance decision](READINESS.md) closes local verification. Only [CI](../.github/workflows/ci.yml) is active. Require both native builds before release preparation. One workspace version, release PR, changelog and tag cover every component. The two CLI manifests keep their original membership. The updater remains CLI-only.

| Manifest | Authenticated payloads |
| --- | --- |
| `checksums.txt` | Two raw CLI executables |
| `archive-checksums.txt` | Two CLI archives and two CLI packages |
| `collector-checksums.txt` | Four raw producers, standalone service and timer, four producer packages |

The [exact inventory](../specs/linux-parity/ROLLOUT.md) includes three detached Ed25519 signatures. There are no legacy Rust release tags. Verify any older Go download using that publisher's own policy. Preserve the original Rust agent source and historical preparation procedure at `b80f0d6`.

## Local rehearsal

Use an isolated checkout and private temporary storage. Requirements: Bash, Python 3.11+, OpenSSL 3, GNU coreutils, binutils, dpkg-dev, GnuPG and the pinned mise build tools. Supply a disposable Ed25519 PEM key file (0600) and its public PEM. Stage the public PEM at `release/public.pem` before building. Keep all private material outside the checkout and artifact directories.

```bash
version=1.0.0
export TZ=UTC
SOURCE_DATE_EPOCH=$(git show -s --format=%ct HEAD)
export SOURCE_DATE_EPOCH
tools/build-arch "$version" amd64 "$dist"
tools/build-arch "$version" arm64 "$dist"
SIGNING_KEY_FILE="$private_pem" release/sign.sh "$version" "$dist"
release/verify-assets.sh "$version" "$dist" "$public_pem"
python3 -B release/publish.py resume-local "$version" "$dist" "$draft" "$public_pem"
```

Start with an empty `dist` directory. The signer requires precisely the 16 payloads, checks the static ELF files and package contents without executing them, then produces three canonical manifests and three raw signatures. The signer accepts only a key **file**. Outside Actions, if the rollout PEM is absent, it derives the verification key from that file for disposable rehearsals. Always run the separate verifier with the independently supplied public key. In Actions, missing or different checked-in key material blocks signing.

For a partial upload, put a subset of the signed files in `draft` first. Existing names must match byte for byte; different bytes stop the operation before any addition. Compare both clean builds at the same epoch, record the 22 hashes, compiler, image, target and commit. Use separate directories for each run. Record any time-dependent OpenPGP metadata separately.

For APT, put only authenticated packages from all retained versions into `packages`, six packages per version across both architectures. Use a **separate** disposable OpenPGP key already imported into a private `GNUPGHOME`. Supply the independently recorded uppercase 40-hex primary fingerprint. The output must be new or empty.

```bash
APT_SIGNING_FINGERPRINT="$fingerprint" release/apt-index.sh "$packages" "$site"
gpgv --keyring "$(realpath "$site/rust-motd-archive-keyring.gpg")" "$site/dists/stable/InRelease"
```

The indexer authenticates both signatures and rechecks package and index hashes. Keep the previous complete tree until verification succeeds. Erase the temporary key storage after the rehearsal.

## Activation checkpoints

1. **CI only.** Keep read-only defaults, full SHA enforcement and the action allowlist. Review new pins and allow them before merging workflow updates. `LINUX_BUILD_IMAGE` pins the official multi-architecture Rust 1.100.1 trixie image by digest. `release/native-build.sh` verifies the architecture-specific mise binary, mounts it read-only and installs Zig from `mise.toml` as the runner UID. Staging checks both compiler versions and adds the native musl target. Until `release/public.pem` exists, only CI copies `release/ci-only.pub` into its ephemeral checkout. Its private half was discarded. Never use that key for installation or publication. Observe dispatch, PR and main push, cancellation and the exact `Required` check name. An unavailable runner blocks promotion. After approval, enable the grouped weekly Cargo and Actions update stream.
2. **Preparation.** Protect `v*` tags and main-only environments. Install a dedicated repository-only App. Set `RELEASE_APP_CLIENT_ID` and `RELEASE_APP_LOGIN` (exact bot login including `[bot]`); scope `RELEASE_APP_PRIVATE_KEY` to `release-prepare` and `release-tag`. Only preparation needs PR and label access. Commit the reviewed **public** `release/public.pem` explicitly (PEMs are ignored by default). Compare its DER SHA-256 fingerprint, installer aliases and embedded updater key out of band. Leave `RELEASE_MODE` unset. Activate `release.yml` and `publish-release.yml`. Successful main push CI or manual preparation rechecks the latest main commit and its Required result. Manually dispatch preparation once for the empty manifest bootstrap. Use conventional squash titles for subsequent main commits. Review the generated 1.0.0 PR (the simple strategy updates the workspace and all four source-less lock entries through TOML selectors), Cargo files, `release/manifest.json`, changelog and migration notes. Approve the exact head, then dispatch `rehearse` with its full SHA and `v1.0.0`. Repeat V11-V14 against release trust.
3. **Publication.** After separate approval, require reviewers on `release-tag`, `release-sign` and `release-publish`. Put `SIGNING_PRIVATE_KEY` only in `release-sign`; keep `rehearsal` secret-free. Set `RELEASE_MODE=publish` only for authorized publication. Merge the approved release PR and require green CI on that merge SHA. Preparation dispatches the publisher explicitly. The tag is created once; builds and uploads use that SHA. The draft stays private until every downloaded byte and signature verifies. Check public lookup, download, installation and updater behavior on both architectures before requesting APT.
4. **APT.** With separate Pages approval, protect `apt-sign` and `github-pages`. Set `APT_SIGNING_FINGERPRINT` independently and store the armored `APT_SIGNING_KEY` only in `apt-sign`. Set `APT_MODE=initial` only for the first manual deployment; initially omit `workflow_run` and `schedule` from the activated copy. After both clients verify the snapshot, enable those triggers with separate recurring approval and set `APT_MODE=refresh`. Refresh verifies the last signed Pages inventory and rebuilds exclusively from signed public release packages. A rehearsal or read-only recovery does not deploy. Weekly refresh is Monday 04:23 UTC. Escalate before validity falls below 14 days; never reuse initial mode to bypass a missing package.

5. **Protect main.** After both architectures receive verified signed packages from APT and refresh is operational, require pull requests and the GitHub Actions `Required` check on `main`. Apply the rule to administrators and automation without direct-push bypasses. Block force pushes and deletion. Verify the effective rules and a normal PR merge before handing installed-host migration to fleet operations.

For each decision record actor, approved SHA, run IDs, tag, release URL, fingerprints, hashes and previous known-good version. A dispatch does not replace approval. Lint disposable `.yml` copies with actionlint and offline zizmor. The two scoped `workflow_run` exceptions require trusted main code and independent source validation; never consume the triggering run's checkout or artifacts.

## Client and recovery checks

After deployment, independently compare the published OpenPGP fingerprint with the keyring's primary fingerprint. Install the verified keyring at `/etc/apt/keyrings/rust-motd-archive-keyring.gpg` and use this source:

```text
deb [signed-by=/etc/apt/keyrings/rust-motd-archive-keyring.gpg] https://calmcacil.github.io/rust-motd/ stable main
```

On disposable clients of each architecture, run an authenticated `apt-get update`, inspect `apt-cache policy rust-motd rust-motd-agent rust-motd-drive-health`, select an older retained `rust-motd=X.Y.Z-1` when available, then install latest and inspect `motd -v`. Retry after Pages propagation errors with authentication enabled.

For a partial draft, dispatch `recover` with the exact original SHA and existing tag. Rebuild with identical inputs. An already public version is verified read-only. Never replace mismatched bytes or move a tag; abandon the failed version and release a higher correction if necessary. Pause failed promotions, preserve the previous APT deployment and roll back clients explicitly. Keep historical release verification keys at `release/keys/vX.Y.Z.pem` before rotating; distribute bridge trust and APT keyring changes through authenticated channels. For compromise, stop publication and reestablish trust out of band.
