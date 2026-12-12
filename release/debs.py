"""Debian payload and control allowlists shared by assembly and inspection."""

from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
UNITS = ("motd-drive-health.service", "motd-drive-health.timer")
CLI = "rust-motd"
AGENT = "rust-motd-agent"
DRIVES = "rust-motd-drive-health"
COMMAND = {CLI: "motd", AGENT: "motd-status-agent", DRIVES: "motd-drive-health"}


def filename(component, version, arch):
    return f"{component}_{version}-1_{arch}.deb"


def unit(name):
    return (ROOT / "drive-health/contrib" / name).read_bytes()


def contents(component, version, arch):
    doc = f"usr/share/doc/{component}"
    files = {}
    hooks = {}
    if component == CLI:
        fields = f"Conflicts: go-motd\nSuggests: {AGENT}, {DRIVES}"
        description = "Linux login report with system and service status"
        files[f"{doc}/copyright"] = (ROOT / "LICENSE").read_bytes()
        files[f"{doc}/config.json.sample"] = (ROOT / "config.json.sample").read_bytes()
    else:
        files[f"{doc}/copyright"] = (ROOT / "docs/agent/COPYRIGHT").read_bytes()
        files[f"{doc}/INSTALL.md"] = (ROOT / "docs/agent/INSTALL.md").read_bytes()
        scripts = ROOT / "packaging/deb"
        check = (scripts / "ownership.sh").read_bytes()
        for hook in ("preinst", "postinst", "prerm", "postrm"):
            body = (scripts / f"{hook}.sh").read_bytes()
            hooks[hook] = body.replace(b". packaging/deb/ownership.sh", check)
        if component == AGENT:
            fields = "Depends: systemd, dbus-user-session, podman, curl, util-linux\nSuggests: vnstat"
            description = "Opt-in rootless Podman workload status socket for MOTD"
        else:
            # Installing smartmontools can enable smartd, a separate polling owner.
            fields = "Depends: systemd\nSuggests: smartmontools (>= 7.3)"
            description = "Opt-in daily MOTD drive snapshot (requires smartctl for probes)"
            for name in UNITS:
                files[f"usr/lib/systemd/system/{name}"] = unit(name).replace(
                    b"ExecStart=/usr/local/bin/", b"ExecStart=/usr/bin/")
    hooks["control"] = f"""Package: {component}
Version: {version}-1
Architecture: {arch}
Section: utils
Priority: optional
Maintainer: rust-motd maintainers <calmcacil@users.noreply.github.com>
Homepage: https://github.com/calmcacil/rust-motd
{fields}
Description: {description}
""".encode()
    return files, hooks


if __name__ == "__main__":
    component, version, arch, tree = sys.argv[1:]
    if component not in COMMAND:
        raise SystemExit("unknown Debian component")
    files, hooks = contents(component, version, arch)
    for name, data in files.items():
        path = Path(tree, name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    for name, data in hooks.items():
        path = Path(tree, "DEBIAN", name)
        path.write_bytes(data)
        path.chmod(0o644 if name == "control" else 0o755)
    print(COMMAND[component])
