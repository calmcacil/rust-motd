#!/usr/bin/env bash

# shellcheck source=packaging/common.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/common.sh"
declare work

# Both installers use the public key from the same trusted checkout as the scripts.
require_release_key() {
    local key=$root/release/public.pem der
    [[ -f $key && ! -L $key ]] || fail 'release/public.pem is not provisioned; installation disabled'
    der=$(openssl pkey -pubin -in "$key" -outform DER | od -An -v -tx1 | tr -d ' \n') ||
        fail 'cannot read release/public.pem with OpenSSL'
    [[ $der =~ ^302a300506032b6570032100[0-9a-f]{64}$ && ! $der =~ 0{64}$ ]] ||
        fail 'expected a nonzero Ed25519 release public key'
}

linux_arch() {
    [[ $(uname -s) == Linux ]] || fail 'only Linux is supported'
    case $(uname -m) in
        x86_64|amd64) echo amd64 ;;
        aarch64|arm64) echo arm64 ;;
        *) fail 'expected Linux amd64 or arm64' ;;
    esac
}

require_tools() {
    local tool
    for tool in openssl sha256sum readelf flock "$@"; do
        command -v "$tool" >/dev/null || fail "missing required tool: $tool"
    done
    command -v curl >/dev/null || command -v wget >/dev/null || fail 'install curl or GNU Wget'
}

# Disable automatic redirects so neither client can leave GitHub release storage.
download() (
    local url=$1 file=$2 limit=$3 status next rc hop
    local headers=$work/headers agent=rust-motd-installer
    # This limit also applies to the response headers, even for a 64-byte signature.
    ulimit -f "$((limit < 65536 ? 64 : (limit + 1023) / 1024))" || fail 'cannot limit download size'
    for hop in 0 1 2 3; do
        rc=0
        if command -v curl >/dev/null; then
            curl -q -gfs --proto '=https' --max-time 5 -A "$agent" -D "$headers" -o "$file" "$url" || rc=$?
        else
            timeout 5 wget --no-config -e netrc=off --no-hsts --no-cookies --tries=1 \
                --max-redirect=0 --server-response -nv -U "$agent" -O "$file" "$url" 2>"$headers" || rc=$?
        fi
        status=$(awk '$1 ~ /^HTTP\// {code=$2} END {print code}' "$headers")
        if [[ $status == 200 && $rc == 0 ]]; then
            [[ -s $file && $(stat -c %s "$file") -le $limit ]] || fail "invalid size: ${file##*/}"
            exit 0
        fi
        [[ $status =~ ^30[12378]$ && $hop -lt 3 ]] || fail "download failed: ${file##*/} (HTTP ${status:-unavailable})"
        next=$(awk 'tolower($1)=="location:" {sub(/\r$/, "", $2); print $2}' "$headers")
        case $next in
            https://release-assets.githubusercontent.com/*|https://objects.githubusercontent.com/*) url=$next ;;
            *) fail 'unexpected download redirect' ;;
        esac
    done
)

latest_version() {
    local tag
    download https://api.github.com/repos/calmcacil/rust-motd/releases/latest "$work/latest.json" 1048575 || exit 1
    tag=$(jq -ers 'select(length == 1) | .[0] | select(.draft == false and .prerelease == false) | .tag_name' \
        "$work/latest.json") || fail 'invalid latest release data'
    [[ $tag == v* ]] || fail 'missing release tag'
    stable_version "${tag#v}" || fail 'expected a stable vX.Y.Z release'
    echo "${tag#v}"
}

verified_asset() {
    local version=$1 asset=$2 base manifest sig name line hash expected='' actual
    base=https://github.com/calmcacil/rust-motd/releases/download/v$version
    manifest=$work/archive-checksums.txt
    sig=$manifest.sig
    download "$base/archive-checksums.txt" "$manifest" 65535
    download "$base/archive-checksums.txt.sig" "$sig" 64
    [[ $(stat -c %s "$sig") == 64 ]] || fail 'invalid signature size'
    openssl pkeyutl -verify -pubin -inkey "$root/release/public.pem" -rawin \
        -in "$manifest" -sigfile "$sig" >/dev/null || fail 'archive manifest signature failed'

    # Reconstruct the canonical inventory, including delimiters, order and final LF.
    for name in motd-"$version"-linux-{amd64,arm64}.tar.gz rust-motd_"$version"-1_{amd64,arm64}.deb; do
        IFS= read -r line || fail 'incomplete archive manifest'
        hash=${line:0:64}
        [[ $hash =~ ^[0-9a-f]{64}$ ]] || fail 'invalid SHA-256 entry'
        printf '%s  %s\n' "$hash" "$name" >>"$work/expected"
        if [[ $asset == "$name" ]]; then expected=$hash; fi
    done <"$manifest"
    [[ -n $expected ]] || fail 'missing archive manifest entry'
    cmp -s "$work/expected" "$manifest" || fail 'unexpected archive manifest inventory'
    download "$base/$asset" "$work/$asset" 104857600
    actual=$(sha256sum <"$work/$asset") || fail 'cannot hash download'
    [[ ${actual%% *} == "$expected" ]] || fail "SHA-256 mismatch: $asset"
}

check_version() {
    local line
    line=$("$1" -v) || fail "cannot run verified $1 -v"
    [[ $line == "MOTD Script v$2 (Built "??????')' && $line =~ [0-9]{6}\)$ ]] || fail "expected motd v$2"
}
