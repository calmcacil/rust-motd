#!/usr/bin/env bash
set -euo pipefail
here=$(dirname -- "$(realpath -- "$0")")
# shellcheck source=packaging/download.sh
source "$here/packaging/download.sh"
# shellcheck source=packaging/migration.sh
source "$here/packaging/migration.sh"

usage() {
    cat <<'EOF'
Usage: install.sh [-d DIR] [-c DIR] [--migrate]
  -d, --dir DIR         Override INSTALL_DIR (default /usr/local/bin)
  -c, --config-dir DIR  Override CONFIG_DIR (default ~/.config/motd)
      --migrate         Replace a verified, backed-up local motd (see docs/INSTALL.md)
  -h, --help            Show this help
EOF
}

sample_needed() {
    local dir file
    for dir in "$config" "$user_config" /opt/motd; do
        [[ -n $dir ]] || continue
        if [[ -e $dir || -L $dir ]]; then
            [[ -d $dir && -x $dir ]] || return 1
        fi
        for file in "$dir"/config.{json,yml,yaml}; do
            [[ ! -e $file && ! -L $file ]] || return 1
        done
    done
}

write_sample() (
    umask 077
    mkdir -p -- "$config" || exit 1
    local sample
    sample=$(mktemp -- "$config/.config.json.XXXXXXXX") || exit 1
    trap 'rm -f -- "$sample"' EXIT
    cat >"$sample" <<'EOF' || exit 1
{
  "services": {"plex": [], "jellyfin": [], "sonarr": [], "radarr": [], "seerr": []},
  "system": {
    "container_status": {"socket_path": "/var/run/motd-status/agent.sock", "max_age": "30s"},
    "tank_mount": "/mnt/tank",
    "network": {"interface": "eth0"}
  }
}
EOF
    sample_needed || exit 0
    ln -T -- "$sample" "$config/config.json" || exit 1
    printf 'Created %s/config.json\n' "$config"
)

dir=${INSTALL_DIR:-/usr/local/bin}
user_config=${HOME:+$HOME/.config/motd}
config=${CONFIG_DIR:-$user_config}
migrate=false
while (($#)); do
    case $1 in
        -h|--help) usage; exit 0 ;;
        --migrate) migrate=true; shift ;;
        -d|--dir|-c|--config-dir)
            [[ -n ${2:-} && $2 != -* ]] || fail "$1 requires a directory"
            if [[ $1 == -d || $1 == --dir ]]; then dir=$2; else config=$2; fi
            shift 2 ;;
        *) fail "unknown option: $1 (try --help)" ;;
    esac
done

arch=$(linux_arch)
require_release_key
require_tools jq tar gzip
mkdir -p -- "$dir" || fail 'cannot create destination; try -d ~/.local/bin'
dir=$(realpath -- "$dir")
target=$dir/motd
exec 9<"$dir"
flock -n 9 || fail 'another installation is active'
require_unmanaged "$target"
replacing=false
if [[ -e $target || -L $target ]]; then
    $migrate || fail "$target already exists; use self-update for Rust or see docs/INSTALL.md for migration"
    require_backup "$target"
    replacing=true
fi
work=$(mktemp -d -- "$dir/.motd.XXXXXXXX") || fail 'destination not writable; try -d ~/.local/bin'
trap 'rm -rf -- "$work"' EXIT
version=$(latest_version)
asset=motd-$version-linux-$arch.tar.gz
verified_asset "$version" "$asset"

# Only stream the named regular member to a private file. Never restore paths.
unset TAR_OPTIONS
member=motd-linux-$arch
archive=$work/$asset
names=$(tar --absolute-names --ignore-zeros --quoting-style=escape -tzf "$archive") || fail 'cannot list archive'
[[ $names == "$member" ]] || fail 'unexpected archive contents'
details=$(tar -tvzf "$archive") || fail 'cannot inspect archive member'
[[ $details == -* ]] || fail 'expected a regular archive member'
staged=$work/motd
(ulimit -f 102400; tar -xOzf "$archive" -- "$member" >"$staged") || fail 'cannot extract executable'
check_binary "$staged" "$arch"
chmod 755 "$staged"
check_version "$staged" "$version"
sync "$staged"
if $replacing; then
    require_backup "$target"
    sync "$target.pre-rust"
    mv -Tf -- "$staged" "$target" || fail "replacement failed; rollback copy: $target.pre-rust"
    printf 'Rollback copy: %s.pre-rust\n' "$target"
else
    require_unmanaged "$target"
    ln -T -- "$staged" "$target" || fail "cannot create $target without overwriting another file"
fi
sync "$dir"
printf 'Installed rust-motd v%s at %s\n' "$version" "$target"
if ! $replacing && [[ -n $config ]] && sample_needed; then
    write_sample || printf 'Could not create optional sample in %s\n' "$config" >&2
fi
