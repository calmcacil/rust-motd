#!/bin/sh
set -eu
[ "$1" = configure ] && [ -d /run/systemd/system ] || exit 0
systemctl daemon-reload
if [ "$DPKG_MAINTSCRIPT_PACKAGE" = rust-motd-agent ] && [ -n "${2:-}" ] &&
    [ -f /etc/systemd/system/motd-status-agent.service ]; then
    if systemctl is-active --quiet motd-status-agent.service; then
        systemctl try-restart motd-status-agent.service && systemctl is-active --quiet motd-status-agent.service && exit 0
        echo 'Agent restart failed; restore the previous verified package and service state' >&2
        exit 1
    fi
fi
