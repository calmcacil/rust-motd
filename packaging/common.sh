#!/usr/bin/env bash

export LC_ALL=C
root=$(realpath -- "${BASH_SOURCE[0]}")
root=${root%/packaging/common.sh}
readonly root

fail() {
    printf 'rust-motd: %s\n' "$*" >&2
    exit 1
}

stable_version() {
    [[ $1 =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]
}

check_binary() {
    local binary=$1 arch=$2 machine header programs
    case $arch in
        amd64) machine='Advanced Micro Devices X86-64' ;;
        arm64) machine=AArch64 ;;
        *) fail "unsupported architecture: $arch" ;;
    esac
    [[ -f $binary && ! -L $binary && -s $binary ]] || fail "expected a regular binary: $binary"
    header=$(readelf -hW -- "$binary") || fail "invalid ELF header: $binary"
    programs=$(readelf -lWd -- "$binary") || fail "invalid ELF program headers: $binary"
    [[ $header == *ELF64* && $header == *'little endian'* && $header == *"$machine"* ]] ||
        fail "expected Linux $arch ELF: $binary"
    [[ $programs == *LOAD* && $programs != *INTERP* && $programs != *NEEDED* ]] ||
        fail "expected a static executable: $binary"
}

prepare_build() {
    stable_version "$1" || fail 'expected a stable version X.Y.Z'
    [[ ${SOURCE_DATE_EPOCH:-} =~ ^[0-9]+$ ]] || fail 'set SOURCE_DATE_EPOCH to the commit timestamp'
    check_binary "$3" "$2"
    umask 022
    mkdir -p -- "$4"
    out=$(realpath -- "$4")
    stage=$(mktemp -d "$out/.package.XXXXXXXX")
    trap 'rm -rf -- "$stage"' EXIT
}

publish_asset() {
    local name=$1
    touch -d "@$SOURCE_DATE_EPOCH" "$stage/$name"
    if ! ln -T -- "$stage/$name" "$out/$name" 2>/dev/null; then
        [[ -f $out/$name && ! -L $out/$name ]] && cmp -s -- "$stage/$name" "$out/$name" &&
            [[ $(stat -c %a "$stage/$name") == "$(stat -c %a "$out/$name")" ]] ||
            fail "cannot publish $name; check output permissions or conflicting bytes/mode"
    fi
}
