# shellcheck shell=sh
# Included in preinst and prerm. Check the old files before dpkg replaces them.
refuse() {
    echo "$DPKG_MAINTSCRIPT_PACKAGE: $*; inspect ownership and follow the migration guide" >&2
    exit 1
}

case $DPKG_MAINTSCRIPT_PACKAGE in
    rust-motd-agent) command=motd-status-agent ;;
    rust-motd-drive-health) command=motd-drive-health ;;
    *) refuse 'unexpected component' ;;
esac
binary=/usr/bin/$command
service=$command.service
managed=false

check_unit() {
    unit=$1
    expected=$2
    for path in /etc/systemd/system /run/systemd/system /usr/local/lib/systemd/system /usr/lib/systemd/system; do
        candidate=$path/$unit
        [ ! -d "$candidate.d" ] || refuse "override directory $candidate.d"
        [ ! -L "$candidate" ] || refuse "linked unit $candidate"
        if [ -e "$candidate" ] && [ "$candidate" != "$expected" ]; then refuse "foreign unit $candidate"; fi
    done
    if [ -d /run/systemd/system ]; then
        fragment=$(systemctl show -p FragmentPath --value "$unit")
        overrides=$(systemctl show -p DropInPaths --value "$unit")
        [ -z "$overrides" ] || refuse "effective overrides for $unit"
        [ -z "$fragment" ] || [ "$fragment" = "$expected" ] || refuse "effective unit $fragment"
        if [ "$(systemctl show -p NeedDaemonReload --value "$unit")" = yes ]; then
            refuse "pending manager reload for $unit"
        fi
    fi
}

if [ "$command" = motd-status-agent ]; then
    file=/etc/systemd/system/$service
    check_unit "$service" "$file"
    if [ -f "$file" ]; then
        if ! grep -q '^# AgentConfig=/' "$file" || ! grep -q '^# AgentSocket=/' "$file" ||
            ! grep -q '^ExecStart=":/usr/bin/motd-status-agent" serve --config ' "$file"; then
            refuse "foreign $file"
        fi
        managed=true
    fi
else
    timer=$command.timer
    for unit in "$service" "$timer"; do
        vendor=/usr/lib/systemd/system/$unit
        check_unit "$unit" "$vendor"
        if [ -f "$vendor" ]; then
            [ "$1" != install ] || refuse "unmanaged $vendor"
            managed=true
        fi
    done
fi

if [ -d /run/systemd/system ]; then
    pid=$(systemctl show -p MainPID --value "$service")
    if [ "$pid" != 0 ]; then
        "$managed" && [ "$1" != install ] || refuse "unexpected running $service"
        if ! [ "/proc/$pid/exe" -ef "$binary" ]; then
            # Container root may lack ptrace access; compare as the service UID and GID.
            [ "$command" = motd-status-agent ] || refuse "unknown executable for $service"
            owner=$(systemctl show -p User --value "$service")
            group=$(systemctl show -p Group --value "$service")
            runuser -u "$owner" -g "$group" -- /usr/bin/test "/proc/$pid/exe" -ef "$binary" ||
                refuse "unknown executable for $service"
        fi
    fi
fi
