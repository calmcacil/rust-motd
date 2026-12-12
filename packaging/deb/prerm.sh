#!/bin/sh
set -eu
[ "$1" = remove ] || exit 0
. packaging/deb/ownership.sh
"$managed" || exit 0
if [ "$command" = motd-drive-health ]; then
    if [ -d /run/systemd/system ]; then systemctl stop "$timer"; fi
    systemctl disable "$timer"
else
    systemctl disable "$service"
fi
if [ -d /run/systemd/system ]; then systemctl stop "$service"; fi
