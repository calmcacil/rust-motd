#!/usr/bin/env bash
set -euo pipefail
[[ ${LINUX_BUILD_IMAGE:-} =~ ^[a-z0-9./_-]+@sha256:[0-9a-f]{64}$ ]] || {
  echo 'Set LINUX_BUILD_IMAGE to a reviewed multi-arch image pinned by digest' >&2
  exit 1
}
docker run --rm --user "$(id -u):$(id -g)" --workdir /work \
  --mount "type=bind,source=$PWD,target=/work" \
  --mount "type=bind,source=$GITHUB_STEP_SUMMARY,target=/summary" \
  -e HOME=/tmp -e GITHUB_STEP_SUMMARY=/summary -e TZ=UTC \
  -e SHA -e TAG -e ARCH -e SOURCE_DATE_EPOCH -e LINUX_BUILD_IMAGE \
  "$LINUX_BUILD_IMAGE" bash -ec '
    mise trust mise.toml
    mise install
    mise exec -- python3 -B release/stage.py build
  '
