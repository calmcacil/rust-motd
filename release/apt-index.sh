#!/usr/bin/env bash
# Input: packages already authenticated against both package-bearing manifests.
set -euo pipefail
[[ $# == 2 ]] || { echo 'usage: apt-index.sh PACKAGES_DIR OUTDIR' >&2; exit 2; }
: "${APT_SIGNING_FINGERPRINT:?OpenPGP fingerprint required}"
fingerprint=$APT_SIGNING_FINGERPRINT
[[ $fingerprint =~ ^[A-F0-9]{40}$ ]] || { echo 'Expected uppercase 40-hex fingerprint' >&2; exit 1; }
export LC_ALL=C TZ=UTC
actual=$(gpg --batch --with-colons --list-secret-keys "$fingerprint" | awk -F: '$1=="fpr" && !n++ {print $10}')
[[ $actual == "$fingerprint" ]] || { echo 'Wrong APT primary key' >&2; exit 1; }
mkdir -p -- "$2"
[[ ! -L $2 && -z $(find "$2" -mindepth 1 -print -quit) ]] || { echo 'Need empty output directory' >&2; exit 1; }
output=$(realpath "$2")
stage=$(mktemp -d "${output}.stage.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
python3 -B "$(dirname "$0")/indexes.py" "$1" "$stage"
(
  cd "$stage"
  keyring=$PWD/rust-motd-archive-keyring.gpg
  gpg --batch --export "$fingerprint" > "$keyring"
  printf '%s\n' "$fingerprint" > signing-key-fingerprint.txt
  touch .nojekyll
  cd dists/stable
  signer=(gpg --batch --local-user "$fingerprint" --digest-algo SHA256)
  "${signer[@]}" --clearsign -o InRelease Release
  "${signer[@]}" --armor --detach-sign -o Release.gpg Release
  gpgv --keyring "$keyring" --output - InRelease | cmp - Release
  gpgv --keyring "$keyring" Release.gpg Release
  awk 'NF == 3 && length($1) == 64 {print $1 "  " $3}' Release | sha256sum -c -
)
chmod 755 "$stage"
mv -T -- "$stage" "$output"
