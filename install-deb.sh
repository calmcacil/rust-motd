#!/usr/bin/env bash
set -euo pipefail
here=$(dirname -- "$(realpath -- "$0")")
# shellcheck source=packaging/download.sh
source "$here/packaging/download.sh"
# shellcheck source=packaging/migration.sh
source "$here/packaging/migration.sh"

version=${1:-}
if ! stable_version "$version" || [[ $# != 1 && ! ( $# == 2 && $2 == --migrate ) ]]; then
    echo 'Usage: install-deb.sh X.Y.Z [--migrate]' >&2
    exit 2
fi
arch=$(linux_arch)
require_release_key
require_tools dpkg dpkg-query dpkg-deb dpkg-divert apt-get
[[ $(dpkg --print-architecture) == "$arch" ]] || fail 'dpkg and Linux architectures differ'
[[ $EUID == 0 ]] || fail 'run this helper as root for package installation'
target=/usr/bin/motd
shadow=/usr/local/bin/motd
replace=false

check_target() {
    local owner diversion
    owner=$(deb_owner "$target")
    diversion=$(dpkg-divert --list "$target") || fail "cannot check diversions on $target"
    [[ ! -L $target && -z $diversion ]] || fail "refusing link or diversion: $target"
    case $owner in
        "rust-motd: $target"|"rust-motd:$arch: $target")
            [[ ! -e $target || -f $target ]] || fail "not a regular file: $target" ;;
        "go-motd:"*) fail 'record the go-motd version and remove it without purging before switching' ;;
        '') [[ ! -e $target ]] || fail "unmanaged file: $target" ;;
        *) fail "foreign package owns $target" ;;
    esac
}

check_target
if [[ -L $shadow && $(readlink "$shadow") == "$target" ]]; then
    : # Already linked.
elif [[ -e $shadow || -L $shadow ]]; then
    if [[ ${2:-} == --migrate ]]; then
        exec 9</usr/local/bin
        flock -n 9 || fail 'another installation is active'
        require_backup "$shadow"
        replace=true
    else
        printf 'Warning: %s may shadow %s; leaving it in place.\n' "$shadow" "$target" >&2
    fi
fi

installing=false
linkdir=''
cleanup() {
    local rc=$?
    if ((rc != 0)) && $installing; then
        printf 'Package operation started. Check %s and %s; current PATH resolves motd to %s.\n' \
            "$target" "$shadow" "$(type -P motd || echo 'no executable')" >&2
    fi
    if [[ -n $linkdir ]]; then rm -rf -- "$linkdir"; fi
    rm -rf -- "$work"
}
work=$(mktemp -d /var/tmp/rust-motd.XXXXXXXX)
trap cleanup EXIT
asset=rust-motd_${version}-1_$arch.deb
verified_asset "$version" "$asset"
deb=$work/$asset
[[ $(dpkg-deb -f "$deb" Package) == rust-motd && $(dpkg-deb -f "$deb" Version) == "$version-1" &&
    $(dpkg-deb -f "$deb" Architecture) == "$arch" ]] || fail 'unexpected Debian package identity'
dpkg-deb -x "$deb" "$work/unpacked" || fail 'cannot inspect package'
binary=$work/unpacked$target
check_binary "$binary" "$arch"

check_target
installing=true
apt-get --no-remove --reinstall install "$deb" || fail 'package installation failed'
[[ $(dpkg-query -W -f='${Status} ${Version} ${Architecture}' rust-motd) == "install ok installed $version-1 $arch" ]] ||
    fail 'unexpected installed rust-motd version or architecture'
[[ -f $target && ! -L $target ]] || fail "expected installed executable at $target"
cmp -s "$binary" "$target" || fail 'installed binary differs from verified package'
check_version "$target" "$version"

if $replace; then
    require_backup "$shadow"
    backup=$(mktemp "$shadow.pre-deb.XXXXXXXX")
    cp --preserve=mode,ownership,timestamps "$shadow" "$backup" || fail "cannot save $backup"
    sync "$backup"
    printf 'Rollback copy: %s\n' "$backup"
    linkdir=$(mktemp -d /usr/local/bin/.motd.XXXXXXXX)
    ln -s "$target" "$linkdir/motd"
    require_backup "$shadow"
    cmp -s "$backup" "$shadow" || fail "executable changed: $shadow"
    mv -Tf "$linkdir/motd" "$shadow" || fail "could not replace $shadow with compatibility link"
    sync /usr/local/bin
fi
printf 'Installed rust-motd %s-1 (%s) at %s.\n' "$version" "$arch" "$target"
