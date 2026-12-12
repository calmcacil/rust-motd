#!/usr/bin/env bash
set -euo pipefail
# shellcheck source=packaging/common.sh
source "$(dirname -- "$0")/common.sh"
[[ $# == 4 || $# == 5 ]] || fail 'usage: package-deb.sh VERSION ARCH BINARY OUTDIR [PACKAGE]'
prepare_build "$@"

component=${5-rust-motd}
tree=$stage/package
mkdir -p "$tree/DEBIAN"
command=$(python3 -B "$root/release/debs.py" "$component" "$1" "$2" "$tree")
name="${component}_$1-1_$2.deb"
install -Dm755 -- "$3" "$tree/usr/bin/$command"
find "$tree" -exec touch -d "@$SOURCE_DATE_EPOCH" {} +
dpkg-deb --root-owner-group -Zxz --threads-max=1 --build "$tree" "$stage/$name"
publish_asset "$name"
