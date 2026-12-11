#!/usr/bin/env bash

deb_owner() {
    local owner
    if owner=$(dpkg-query -S -- "$1" 2>/dev/null); then
        printf '%s\n' "$owner"
    elif [[ $? != 1 ]]; then
        fail "cannot query package ownership: $1"
    fi
}

require_unmanaged() {
    local path=$1 owner
    if command -v dpkg-query >/dev/null; then
        owner=$(deb_owner "$path") || exit 1
        [[ -z $owner ]] || fail "package-owned destination: $path"
    fi
    if command -v apk >/dev/null && apk info --who-owns "$path" >/dev/null 2>&1; then
        fail "package-owned destination: $path"
    fi
    if command -v rpm >/dev/null && rpm -qf "$path" >/dev/null 2>&1; then
        fail "package-owned destination: $path"
    fi
}

# There is no Go trust root in this project. Require an operator-verified,
# independent backup; the embedded version format alone is not authentication.
require_backup() {
    local path=$1 backup=$1.pre-rust
    [[ -f $path && ! -L $path && -x $path ]] || fail "refusing non-executable or link: $path"
    require_unmanaged "$path"
    [[ -f $backup && ! -L $backup && -x $backup && ! $backup -ef $path ]] ||
        fail "stage a verified rollback copy at $backup first (see docs/INSTALL.md)"
    cmp -s -- "$path" "$backup" || fail "rollback copy differs from $path"
    readelf -h -- "$backup" >/dev/null || fail "unrecognized ELF: $path"
    grep -aFq 'MOTD Script v' "$backup" || fail "unrecognized executable: $path"
}
