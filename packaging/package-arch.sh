#!/usr/bin/env bash
set -euo pipefail
# shellcheck source=packaging/common.sh
source "$(dirname -- "$0")/common.sh"
[[ $# == 5 ]] || fail 'usage: package-arch.sh VERSION ARCH RAW_BINARY DEB_BINARY OUTDIR'
prepare_build "$1" "$2" "$3" "$5"
if cmp -s -- "$3" "$4"; then
    fail 'standalone and deb payloads must be distinct builds'
fi

raw=motd-linux-$2
archive=motd-$1-linux-$2.tar.gz
unset TAR_OPTIONS GZIP
install -m755 -- "$3" "$stage/$raw"
tar --format=ustar --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" \
    -C "$stage" -cf - "$raw" | gzip -n >"$stage/$archive"
"$root/packaging/package-deb.sh" "$1" "$2" "$4" "$stage"
publish_asset "$raw"
publish_asset "$archive"
publish_asset "rust-motd_$1-1_$2.deb"
