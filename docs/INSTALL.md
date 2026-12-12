# Install rust-motd on Linux

Use the [APT repository](#apt-repository) on Debian and Ubuntu. [The latest stable release](https://github.com/calmcacil/rust-motd/releases/latest) also includes standalone binaries and Debian packages with signed checksum manifests.

Use `amd64` for x86_64 or `arm64` for aarch64. Install the system CA bundle for HTTPS, including any local CA you rely on. Install time zone data if you need local calendar rules.

## Build and compare

From a reviewed checkout with the tools pinned in `mise.toml`:

```sh
mise run build
type -a motd
./bin/motd -v
./bin/motd check-config
./bin/motd -no-color
./bin/motd -json
```

Use the full path to each trusted executable for comparison. Record the previous path, file hash, shell resolution and package version before switching. A local build says `vdev`; Go and Rust release numbers are independent. Keep Go in place until you've compared both reports and confirmed you can restore it.

## Verify a release

Use the scripts, `packaging/` and `release/public.pem` together from a trusted checkout. The Ed25519 public key's DER SHA-256 is `d832c702ba61dfc1683c595507d26512de91958aaa8ec760eccf3f8966ddb928`. Confirm it through an independent trusted channel. Stop if the fingerprint is missing or differs.

```sh
openssl pkey -pubin -in release/public.pem -outform DER | sha256sum
```

For manual staging, download `motd-linux-A`, `motd-V-linux-A.tar.gz`, `checksums.txt`, `archive-checksums.txt` and both corresponding `.sig` files from the same `calmcacil/rust-motd` release `vV` into a new private directory. Substitute your version and architecture. In that directory, use Bash with `key` set to the absolute path to the verified public key:

```bash
set -euo pipefail
V=1.0.1 A=amd64
raw=motd-linux-$A
archive=motd-$V-linux-$A.tar.gz
for manifest in checksums.txt archive-checksums.txt; do
    openssl pkeyutl -verify -pubin -inkey "$key" -rawin -in "$manifest" -sigfile "$manifest.sig"
done
for file in "$raw" "$archive"; do
    manifest=checksums.txt
    if [[ $file == "$archive" ]]; then manifest=archive-checksums.txt; fi
    digest=$(awk -v name="$file" '$2 == name {print $1}' "$manifest")
    [[ $digest =~ ^[0-9a-f]{64}$ ]]
    printf '%s  %s\n' "$digest" "$file" | sha256sum --check --strict
done
[[ $(tar -Ptzf "$archive") == "$raw" && $(tar -tvzf "$archive") == -* ]]
tar -xOzf "$archive" -- "$raw" | cmp - "$raw"
chmod 755 "$raw"
"./$raw" -v
```

Confirm `vV` and repeat the comparison above with the staged executable. Keep a verified copy for rollback. The archive must contain only that same executable.

## Standalone installer

Both helpers need Bash, GNU coreutils, binutils, `flock`, OpenSSL with Ed25519 `pkeyutl -rawin`, and curl or GNU Wget. The standalone helper also uses `jq`, GNU tar and gzip. Use directories writable only by trusted users. For a user install:

```sh
./install.sh -d "$HOME/.local/bin"
export PATH="$HOME/.local/bin:$PATH"
hash -r
type -a motd
motd -v
motd check-config
```

`-d/--dir` and `-c/--config-dir` override `INSTALL_DIR` and `CONFIG_DIR`. Defaults are `/usr/local/bin` and `~/.config/motd` for the invoking user. On a clean install the helper creates a 0600 `config.json` with empty services, the default status socket and age, `/mnt/tank` and `eth0`. Existing user, system (`/opt/motd`) or destination settings, including legacy YAML, suppress the sample. A custom sample location needs `motd -config /absolute/path/config.json`. Configuration is optional.

For a trusted standalone Rust release, use `motd self-update`. `--force` permits unattended replacement even with an equal or older latest version. Keep a separate verified rollback copy before updating. For an optional Bash login hook, put `[[ $- == *i* && -t 1 ]] && "$HOME/.local/bin/motd"` in your interactive login profile. The helpers never edit shell or PAM files.

## Migrate a local executable

Only switch an unmanaged, known `motd`. Verify it against the original publisher's trusted digest or your own trusted build record. The installers never execute the old file to identify it. Stage an independent backup next to it, for example:

```sh
old=/usr/local/bin/motd
cp -n --preserve=mode,ownership,timestamps "$old" "$old.pre-rust"
cmp "$old" "$old.pre-rust"
```

Stop if the backup already existed or differs. For standalone, use `./install.sh --migrate -d /usr/local/bin` as the directory owner. For a package, use the verified helper below with `--migrate`. Both check the backup and refuse custom links, unknown executables and package-owned paths. Leave alternate installs outside these paths in place and choose the desired path explicitly.

## Debian and Ubuntu

Run package operations as root from a trusted directory. Inspect `dpkg-query -S /usr/bin/motd` and the file itself first. Stop on a diversion, unmanaged file, link or foreign owner. If `go-motd` is installed, record `dpkg-query -W go-motd` and secure a verified copy of that version, then explicitly `apt-get remove go-motd` without purging. The packages conflict.

Run `./install-deb.sh 1.0.1` with the desired unprefixed version. It verifies the archive manifest, package, architecture and installed version. It installs `/usr/bin/motd` and only copyright and `config.json.sample` under `/usr/share/doc/rust-motd/`. It adds no APT source. Package builds use APT or the verified helper for upgrades and refuse `self-update`, including `--force`.

`/usr/local/bin/motd` can still win on PATH. With the verified backup above, `./install-deb.sh 1.0.1 --migrate` also saves a unique `motd.pre-deb.*` and atomically replaces that local executable with a link to `/usr/bin/motd` after installation. Record the exact backup name. A correct link needs no change. If migration fails, check both paths before retrying; the package may already be installed.

## APT repository

The **APT primary key fingerprint** is `EB306EC40095F81EBE18031BE448CD5AD14FA004`. Confirm it through a trusted channel independent of the APT site. From a new private directory, download and inspect the keyring:

```sh
curl -fsS https://calmcacil.github.io/rust-motd/rust-motd-archive-keyring.gpg -o rust-motd-archive-keyring.gpg
gpg --show-keys --fingerprint rust-motd-archive-keyring.gpg
```

Stop unless there is exactly one primary key and its fingerprint matches. The signing subkey has a different fingerprint. After the collision checks above, run as root:

```sh
install -Dm644 rust-motd-archive-keyring.gpg /etc/apt/keyrings/rust-motd-archive-keyring.gpg
echo 'deb [signed-by=/etc/apt/keyrings/rust-motd-archive-keyring.gpg] https://calmcacil.github.io/rust-motd/ stable main' > /etc/apt/sources.list.d/rust-motd.list
apt-get update
apt-cache policy rust-motd rust-motd-agent rust-motd-drive-health
```

Confirm the authenticated origin and candidate, then `apt-get --no-remove install rust-motd`. APT leaves any standalone CLI in place. The CLI only suggests the optional producers. Neither `install.sh` nor `install-deb.sh` installs them.

If a locally built candidate already has the published version, a normal install can leave the local binary in place. Save the local package for rollback. Once `apt-cache policy` shows the authenticated repository for that exact version, explicitly reinstall each selected package, for example `apt-get --no-remove --reinstall install rust-motd=1.0.1-1`. Compare the installed executable with the one extracted from the verified release package.

Reinstalling an active packaged agent can restart it. Systemd can report `active` before the socket accepts connections. Check the socket as a reader before proceeding to another component. If the first connection fails, retry once after one second and inspect the journal if it still fails.

For workload status select `apt-get --no-remove install rust-motd-agent`. For daily drive snapshots select `apt-get --no-remove install rust-motd-drive-health`. Neither package requires the CLI or the other producer. Follow [producer preflight, activation and recovery](agent/INSTALL.md) before changing ownership. Installation alone does not initialize services. Verify `systemctl cat` and effective paths before activation. Use APT to upgrade, downgrade or remove each package independently; `motd self-update` only replaces a standalone CLI.

## Roll back

- **Standalone:** restore the recorded verified binary (including `motd.pre-rust` for Go) over the Rust path with a same-directory `mv -Tf`. For a clean install remove only the new executable or undo its PATH entry.
- **Older Rust package:** check available signed versions with `apt-cache policy rust-motd` and explicitly select one, for example `apt-get --no-remove install rust-motd=1.0.0-1`. Alternatively run the verified package helper with the older version.
- **Local executable after package migration:** confirm `readlink /usr/local/bin/motd` is `/usr/bin/motd` and that this is the link created during migration. Use `mv -Tf "$backup" /usr/local/bin/motd` with the recorded `motd.pre-deb.*` path. Remove `rust-motd` if no longer needed.
- **Go package:** remove only a compatibility link you created, `apt-get remove rust-motd`, then reinstall the recorded Go package/version from its authenticated source. To retire the Rust repository, remove its `rust-motd.list` and keyring above and run `apt-get update`.

After any switch, clear the shell's command cache (`hash -r` in Bash), check `type -a motd`, `motd -v` and `motd check-config`, then confirm the next login uses the intended executable. Keep user and system settings, login hooks and the status agent intact.
