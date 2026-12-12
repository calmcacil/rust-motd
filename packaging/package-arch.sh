#!/usr/bin/env bash
set -euo pipefail
# shellcheck source=packaging/common.sh
source "$(dirname -- "$0")/common.sh"
[[ $# == 6 ]] || fail 'usage: package-arch.sh VERSION ARCH RAW_BINARY DEB_BINARY OUTDIR PRODUCER_DIR'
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
for command in motd-status-agent motd-drive-health; do
    component=rust-motd-agent
    if [[ $command == motd-drive-health ]]; then component=rust-motd-drive-health; fi
    install -m755 -- "$6/$command" "$stage/$command-linux-$2"
    "$root/packaging/package-deb.sh" "$1" "$2" "$stage/$command-linux-$2" "$stage" "$component"
    publish_asset "$command-linux-$2"
    publish_asset "${component}_$1-1_$2.deb"
done
if [[ $2 == amd64 ]]; then
    for unit in motd-drive-health.service motd-drive-health.timer; do
        install -m644 -- "$root/drive-health/contrib/$unit" "$stage/$unit"
        publish_asset "$unit"
    done
fi
publish_asset "$raw"
publish_asset "$archive"
publish_asset "rust-motd_$1-1_$2.deb"
