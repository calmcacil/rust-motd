#!/usr/bin/env bash
set -euo pipefail
[[ $# == 2 ]] || { echo 'usage: sign.sh VERSION DIST_DIR' >&2; exit 2; }
: "${SIGNING_KEY_FILE:?private Ed25519 PEM file required}"
exec python3 -B "$(dirname "$0")/assets.py" sign "$@"
