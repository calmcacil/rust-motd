"""One inventory for native builds, signing, public downloads and APT."""

import hashlib
import io
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tarfile
import tempfile

import debs

TARGETS = {"amd64": "x86_64-unknown-linux-musl", "arm64": "aarch64-unknown-linux-musl"}
VERSION = r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}"
PUBLIC = Path(__file__).with_name("public.pem")
RAW = "checksums.txt"
ARCHIVES = "archive-checksums.txt"
COLLECTORS = "collector-checksums.txt"
EXECUTABLES = {f"{cmd}-linux-{arch}" for cmd in debs.COMMAND.values() for arch in TARGETS}


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def version_tuple(version):
    require(re.fullmatch(VERSION, version), "expected canonical X.Y.Z")
    return tuple(map(int, version.split(".")))


def packages(version, arch):
    version_tuple(version)
    require(arch in TARGETS, "unsupported architecture")
    return {debs.filename(pkg, version, arch): pkg for pkg in debs.COMMAND}


def archive_name(version, arch):
    return f"motd-{version}-linux-{arch}.tar.gz"


def names(version, arch):
    lane = {archive_name(version, arch), *packages(version, arch)}
    lane.update(name for name in EXECUTABLES if name.endswith("-" + arch))
    if arch == "amd64":
        lane.update(debs.UNITS)
    return lane


def manifests(version):
    raw = {f"motd-linux-{arch}" for arch in TARGETS}
    archives = {archive_name(version, arch) for arch in TARGETS}
    archives.update(debs.filename(debs.CLI, version, arch) for arch in TARGETS)
    payloads = set().union(*(names(version, arch) for arch in TARGETS))
    return {RAW: sorted(raw), ARCHIVES: sorted(archives), COLLECTORS: sorted(payloads - raw - archives)}


def inventory(version, signed=True):
    files = set()
    for manifest, payloads in manifests(version).items():
        files.update(payloads)
        if signed:
            files.update((manifest, manifest + ".sig"))
    return files


def regular(path):
    info = path.lstat()
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, f"unsafe file: {path.name}")
    return info


def exact(directory, expected):
    actual = {p.name for p in directory.iterdir()}
    require(actual == set(expected), f"inventory mismatch: {sorted(actual ^ set(expected))!r}")
    for name in actual:
        regular(directory / name)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def elf(data, arch):
    require(data[:7] == b"\x7fELF\x02\x01\x01" and len(data) >= 64 and
            int.from_bytes(data[18:20], "little") == {"amd64": 62, "arm64": 183}[arch],
            f"wrong ELF for {arch}")
    offset = int.from_bytes(data[32:40], "little")
    count = int.from_bytes(data[56:58], "little")
    require(data[54:56] == b"\x38\0" and count and offset + count * 56 <= len(data),
            "invalid ELF program headers")
    kinds = {int.from_bytes(data[i:i+4], "little") for i in range(offset, offset + count * 56, 56)}
    require(1 in kinds and 3 not in kinds, "missing load segment or unexpected ELF interpreter")
    with tempfile.NamedTemporaryFile() as binary:
        binary.write(data)
        binary.flush()
        dynamic = subprocess.check_output(["readelf", "-d", binary.name])
        require(b"(NEEDED)" not in dynamic, "unexpected dynamic dependency")


def package(path, version, arch, *, staged=False):
    component = packages(version, arch).get(path.name)
    require(component, "incorrect deb filename")
    regular(path)
    files, controls = debs.contents(component, version, arch)
    binary = "usr/bin/" + debs.COMMAND[component]
    files[binary] = None
    executable = None
    for option, allowed in [("--ctrl-tarfile", controls), ("--fsys-tarfile", files)]:
        data = subprocess.check_output(["dpkg-deb", option, path])
        dirs = {str(d) for name in allowed for d in Path(name).parents}
        seen = set()
        with tarfile.open(fileobj=io.BytesIO(data)) as tar:
            for item in tar:
                name = item.name.removeprefix("./")
                mode = 0o755 if item.isdir() or name == binary or (name in controls and name != "control") else 0o644
                require(item.uid == item.gid == 0 and item.mode == mode and name not in seen and
                        ((item.isdir() and name in dirs) or (item.isfile() and name in allowed)),
                        f"{path.name}: unsafe member {item.name!r}")
                seen.add(name)
                if item.isdir():
                    continue
                content = tar.extractfile(item).read()
                if name == binary:
                    elf(content, arch)
                    executable = content
                elif staged or name == "control":
                    require(content == allowed[name], f"{path.name}: unexpected {name}")
        require(not allowed.keys() - seen, f"{path.name}: missing package files")
    return executable


def inspect_lane(directory, version, arch):
    for filename, component in packages(version, arch).items():
        raw = directory / f"{debs.COMMAND[component]}-linux-{arch}"
        info = regular(raw)
        require(stat.S_IMODE(info.st_mode) == 0o755 and info.st_size <= 100 * 1024**2,
                f"{raw.name}: invalid mode or size")
        data = raw.read_bytes()
        elf(data, arch)
        packaged = package(directory / filename, version, arch, staged=True)
        if component != debs.CLI:
            require(packaged == data, f"{filename}: producer binary mismatch")
            continue
        require(packaged != data, "CLI deb must be built separately")
        archive = directory / archive_name(version, arch)
        regular(archive)
        with tarfile.open(archive, "r:gz") as tar:
            items = tar.getmembers()
            require(len(items) == 1 and items[0].name == raw.name and items[0].isfile() and
                    items[0].uid == items[0].gid == 0 and items[0].mode == 0o755 and
                    items[0].size == len(data) and tar.extractfile(items[0]).read() == data,
                    f"{archive.name}: expected one root-owned matching executable")
    for name in names(version, arch).intersection(debs.UNITS):
        require((directory / name).read_bytes() == debs.unit(name), f"unexpected {name}")


def public_der(pem):
    der = subprocess.check_output(["openssl", "pkey", "-pubin", "-in", pem, "-outform", "DER"])
    require(len(der) == 44 and der.startswith(bytes.fromhex("302a300506032b6570032100")) and
            any(der[12:]), "invalid Ed25519 public key")
    return der


def verify_manifest(directory, manifest, expected, public):
    path = directory / manifest
    sig = directory / (manifest + ".sig")
    require(regular(sig).st_size == 64 and regular(path).st_size < 65536, "bad signature or manifest size")
    public_der(public)
    subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-inkey", public,
                    "-in", path, "-sigfile", sig], check=True)
    data = path.read_bytes()
    pattern = b"".join(rb"([0-9a-f]{64})  " + re.escape(name.encode()) + b"\n" for name in expected)
    match = re.fullmatch(pattern, data)
    require(match, f"{manifest}: noncanonical or ambiguous entries")
    return dict(zip(expected, (value.decode() for value in match.groups())))


def collectors(version, directory, public):
    payloads = manifests(version)[COLLECTORS]
    standalone = {name for name in payloads if not name.endswith(".deb")}
    exact(directory, standalone | {COLLECTORS, COLLECTORS + ".sig"})
    hashes = verify_manifest(directory, COLLECTORS, payloads, public)
    for name in standalone:
        path = directory / name
        require(digest(path) == hashes[name], f"{name}: digest mismatch")
        if name in debs.UNITS:
            require(path.read_bytes() == debs.unit(name), f"unexpected {name}")
        else:
            elf(path.read_bytes(), name.rsplit("-", 1)[1])
    print(f"Verified standalone collectors for v{version}")


def verify(version, directory, public):
    exact(directory, inventory(version))
    for manifest, payloads in manifests(version).items():
        for name, expected in verify_manifest(directory, manifest, payloads, public).items():
            require(digest(directory / name) == expected, f"{name}: digest mismatch")
    for arch in TARGETS:
        inspect_lane(directory, version, arch)
    print(f"Verified {len(inventory(version))} assets for v{version}")


def sign(version, directory):
    key = Path(os.environ.pop("SIGNING_KEY_FILE"))
    require(regular(key).st_mode & 0o077 == 0, "private key must be owner-only")
    exact(directory, inventory(version, signed=False))
    for arch in TARGETS:
        inspect_lane(directory, version, arch)
    with tempfile.TemporaryDirectory() as temp:
        derived = Path(temp) / "public.pem"
        with key.open("rb") as stream:
            subprocess.run(["openssl", "pkey", "-pubout", "-out", derived], stdin=stream, check=True)
        public = PUBLIC if PUBLIC.exists() or os.getenv("GITHUB_ACTIONS") else derived
        require(public_der(derived) == public_der(public), "signing key does not match release/public.pem")
        for manifest, payloads in manifests(version).items():
            path = directory / manifest
            with path.open("xb") as stream:
                for name in payloads:
                    stream.write(f"{digest(directory / name)}  {name}\n".encode("ascii"))
            with key.open("rb") as stream, (directory / (manifest + ".sig")).open("xb") as sig:
                subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", "/dev/stdin",
                                "-in", path], stdin=stream, stdout=sig, check=True)
        verify(version, directory, public)


if __name__ == "__main__":
    command, version, directory, *args = sys.argv[1:]
    if command == "sign":
        sign(version, Path(directory))
    elif command == "verify":
        verify(version, Path(directory), Path(args[0]))
    elif command == "collectors":
        collectors(version, Path(directory), Path(args[0]))
    elif command == "inspect":
        inspect_lane(Path(directory), version, args[0])
    else:
        raise SystemExit("expected sign, verify, collectors or inspect")
