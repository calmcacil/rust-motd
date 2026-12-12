#!/usr/bin/env bash
set -euo pipefail
[[ ${LINUX_BUILD_IMAGE:-} =~ ^[a-z0-9./_-]+@sha256:[0-9a-f]{64}$ ]] || {
  echo 'Set LINUX_BUILD_IMAGE to a reviewed multi-arch image pinned by digest' >&2
  exit 1
}
case $ARCH in
  amd64) mise_arch=x64; mise_sha=c72477ae6c3a8e7d817a322f43da70e4643e75ee5c21265f1c19c894273b7428 ;;
  arm64) mise_arch=arm64; mise_sha=6ee0bd8173f1347514f4974d55fb1fae13aa7f6de0a55338adbefa0667cad7e5 ;;
  *) echo "Unsupported architecture: $ARCH" >&2; exit 1 ;;
esac
mise=$(mktemp)
trap 'rm -f -- "$mise"' EXIT
curl -fsSL --retry 3 "https://github.com/jdx/mise/releases/download/v2026.10.8/mise-v2026.10.8-linux-$mise_arch" -o "$mise"
echo "$mise_sha  $mise" | sha256sum -c -
chmod 755 "$mise"
cache_args=()
if [[ ${CI_CARGO_CACHE:-} == 1 ]]; then
  mkdir -p .ci-cargo/registry
  cache_args+=(--mount "type=bind,source=$PWD/.ci-cargo/registry,target=/usr/local/cargo/registry")
fi
docker run --rm "${cache_args[@]}" --user "$(id -u):$(id -g)" --workdir /work \
  --mount "type=bind,source=$mise,target=/usr/local/bin/mise,readonly" \
  --mount "type=bind,source=$PWD,target=/work" \
  --mount "type=bind,source=$GITHUB_STEP_SUMMARY,target=/summary" \
  -e HOME=/tmp -e GITHUB_STEP_SUMMARY=/summary -e TZ=UTC \
  -e SHA -e TAG -e ARCH -e SOURCE_DATE_EPOCH -e LINUX_BUILD_IMAGE \
  "$LINUX_BUILD_IMAGE" bash -ec '
    mise trust mise.toml
    mise install zig
    export PATH="$(mise where zig)/bin:$PATH"
    python3 -B release/stage.py build
  '
