"""Stage a complete, version-retaining APT tree before signing."""

from datetime import datetime, timedelta, timezone
from email.utils import format_datetime
import gzip
from pathlib import Path
import re
import shutil
import subprocess
import sys

from assets import TARGETS, VERSION, digest, exact, packages, package, require, version_tuple


def stage(source, root):
    pool = Path("pool/main/r/rust-motd")
    (root / pool).mkdir(parents=True)
    versions = set()
    for path in sorted(source.iterdir()):
        match = re.fullmatch(rf"[a-z-]+_({VERSION})-1_(amd64|arm64)\.deb", path.name)
        require(match, f"unexpected package: {path.name!r}")
        version, arch = match.groups()
        require(version_tuple(version) >= (1, 0, 0), "pre-bootstrap package")
        package(path, version, arch)
        versions.add(version)
        dest = root / pool / path.name
        shutil.copyfile(path, dest)
        dest.chmod(0o644)
    require(versions, "no packages")
    exact(source, {name for v in versions for arch in TARGETS for name in packages(v, arch)})
    suite = root / "dists/stable"
    for arch in TARGETS:
        index = suite / f"main/binary-{arch}/Packages"
        index.parent.mkdir(parents=True)
        records = subprocess.check_output(["dpkg-scanpackages", "--multiversion", "--arch", arch,
                                           "pool", "/dev/null"], cwd=root)
        expected = {str(pool / name): (component, f"{v}-1", arch) for v in versions
                    for name, component in packages(v, arch).items()}
        require(records.strip(), f"empty {arch} package index")
        for record in records.decode().strip().split("\n\n"):
            fields = dict(line.split(": ", 1) for line in record.splitlines() if ": " in line)
            path = fields["Filename"]
            require(path in expected and digest(root / path) == fields["SHA256"], "invalid package index")
            require(expected.pop(path) == (fields["Package"], fields["Version"], fields["Architecture"]),
                    "wrong package identity in index")
        require(not expected, f"missing {arch} packages: {sorted(expected)}")
        index.write_bytes(records)
        index.with_suffix(".gz").write_bytes(gzip.compress(records, mtime=0))
    now = datetime.now(timezone.utc)
    with (suite / "Release").open("w") as stream:
        stream.write("Origin: rust-motd\nLabel: rust-motd\nSuite: stable\nCodename: stable\n"
                     "Components: main\nArchitectures: amd64 arm64\n")
        stream.write(f"Date: {format_datetime(now, usegmt=True)}\n")
        stream.write(f"Valid-Until: {format_datetime(now + timedelta(days=30), usegmt=True)}\nSHA256:\n")
        for path in sorted(suite.glob("main/*/Packages*")):
            stream.write(f" {digest(path)} {path.stat().st_size} {path.relative_to(suite)}\n")


if __name__ == "__main__":
    stage(*map(Path, sys.argv[1:]))
