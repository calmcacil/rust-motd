#!/bin/sh
set -eu
case $1 in install|upgrade) ;; *) exit 0 ;; esac
. packaging/deb/ownership.sh
for path in /usr/local/bin/"$command" /usr/local/sbin/"$command"; do
    if [ -e "$path" ] || [ -L "$path" ]; then refuse "shadowing $path"; fi
done
if [ -L "$binary" ] || { [ "$1" = install ] && [ -e "$binary" ]; }; then
    refuse "unmanaged $binary"
fi
