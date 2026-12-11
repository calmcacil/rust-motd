#!/usr/bin/env bash
set -euo pipefail
# shellcheck source=packaging/common.sh
source "$(dirname -- "$0")/common.sh"
[[ $# == 4 ]] || fail 'usage: package-deb.sh VERSION ARCH BINARY OUTDIR'
prepare_build "$@"

name="rust-motd_$1-1_$2.deb"
tree=$stage/package
doc=$tree/usr/share/doc/rust-motd
install -Dm755 -- "$3" "$tree/usr/bin/motd"
install -Dm644 -- "$root/LICENSE" "$doc/copyright"
install -m644 -- "$root/config.json.sample" "$doc/"
mkdir "$tree/DEBIAN"
cat >"$tree/DEBIAN/control" <<EOF
Package: rust-motd
Version: $1-1
Architecture: $2
Section: utils
Priority: optional
Maintainer: rust-motd maintainers <calmcacil@users.noreply.github.com>
Homepage: https://github.com/calmcacil/rust-motd
Conflicts: go-motd
Description: Linux login report with system and service status
EOF
find "$tree" -exec touch -d "@$SOURCE_DATE_EPOCH" {} +
dpkg-deb --root-owner-group -Zxz --threads-max=1 --build "$tree" "$stage/$name"
publish_asset "$name"
