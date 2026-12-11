#!/usr/bin/env bash
set -euo pipefail
[[ $# == 3 ]] || { echo 'usage: verify-assets.sh VERSION DIST_DIR PUBLIC_PEM' >&2; exit 2; }
exec python3 -B "$(dirname "$0")/assets.py" verify "$@"
