"""Bind native build outputs to a run and inspect archives before unpacking."""

import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib
import zipfile

from assets import EXECUTABLES, TARGETS, digest, exact, inspect_lane, inventory, names, require
from github import API, guard, pages, summary


def metadata(directory, arch):
    image = os.environ["LINUX_BUILD_IMAGE"]
    require(re.fullmatch(r"[a-z0-9./_-]+@sha256:[0-9a-f]{64}", image), "pin LINUX_BUILD_IMAGE by digest")
    version = os.environ["TAG"][1:]
    return dict(sha=os.environ["SHA"], target=TARGETS[arch], image=image, version=version,
                epoch=int(os.environ["SOURCE_DATE_EPOCH"]),
                hashes={name: digest(directory / name) for name in names(version, arch)})


def build(arch):
    def text(*cmd):
        return subprocess.check_output(cmd, text=True).strip()

    require(text("uname", "-m") == TARGETS[arch].split("-")[0], "native runner required")
    tools = tomllib.loads(Path("mise.toml").read_text())["tools"]
    require(text("rustc", "-V").split()[1] == tools["rust"], "builder Rust version differs from mise.toml")
    require(text("zig", "version") == tools["zig"], "builder Zig version differs from mise.toml")
    require(text("git", "rev-parse", "HEAD") == os.environ["SHA"], "wrong checkout")
    epoch = text("git", "show", "-s", "--format=%ct", "HEAD")
    require(os.environ.setdefault("SOURCE_DATE_EPOCH", epoch) == epoch, "incorrect source epoch")
    version = os.environ["TAG"][1:]
    directory = Path("dist")
    subprocess.run(["rustup", "target", "add", TARGETS[arch]], check=True)
    directory.mkdir()
    subprocess.run(["tools/build-arch", version, arch, directory], check=True)
    exact(directory, names(version, arch))
    require(text(directory / f"motd-status-agent-linux-{arch}", "version") == "v" + version,
            "wrong native agent version")
    info = metadata(directory, arch)
    info["compiler"] = text("rustc", "-Vv")
    encoded = json.dumps(info, indent=2)
    (directory / "build.json").write_text(encoded)
    summary(f"```json\n{encoded}\n```")


def fetch(name, directory, expected=None):
    run = os.environ["GITHUB_RUN_ID"]
    found = [a for a in pages(f"actions/runs/{run}/artifacts", "artifacts") if a["name"] == name]
    require(len(found) == 1 and not found[0]["expired"], f"missing or ambiguous artifact: {name}")
    item = found[0]
    with tempfile.TemporaryDirectory() as temp:
        archive = Path(temp) / "artifact.zip"
        with archive.open("wb") as stream:
            subprocess.run(["gh", "api", API + f"actions/artifacts/{item['id']}/zip"], stdout=stream, check=True)
        require("sha256:" + digest(archive) == item["digest"], "artifact digest mismatch")
        with zipfile.ZipFile(archive) as z:
            files = z.namelist()
            require(files and len(set(files)) == len(files) and (expected is None or set(files) == expected),
                    "unexpected artifact inventory")
            for member in z.infolist():
                name = member.filename
                kind = stat.S_IFMT(member.external_attr >> 16)
                require(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*", name) and kind in (0, stat.S_IFREG)
                        and member.file_size <= 128 * 1024**2, "unsafe artifact entry")
                dest = directory / name
                with z.open(member) as src, dest.open("xb") as out:
                    shutil.copyfileobj(src, out)
                if name in EXECUTABLES:
                    dest.chmod(0o755)


def assemble(directory, prefix, version):
    compilers = set()
    for arch in TARGETS:
        fetch(f"{prefix}-{arch}", directory, {*names(version, arch), "build.json"})
        record = directory / "build.json"
        info = json.loads(record.read_text())
        compiler = info.pop("compiler")
        require(compiler.startswith("rustc ") and info == metadata(directory, arch), "build metadata mismatch")
        compilers.add(compiler.splitlines()[0])
        record.unlink()
        inspect_lane(directory, version, arch)
    require(len(compilers) == 1, "compiler mismatch")
    exact(directory, inventory(version, signed=False))
    summary(f"Inspected both unsigned v{version} lanes.")


if __name__ == "__main__":
    command = sys.argv[1]
    if command == "build":
        build(os.environ["ARCH"])
    else:
        guard()
        dest = Path("dist")
        dest.mkdir()
        if command == "packages":
            fetch("packages-" + os.environ["GITHUB_RUN_ID"], dest)
        elif command in ("assemble", "signed"):
            prefix = os.environ["GITHUB_RUN_ID"] + "-" + os.environ["SHA"]
            version = os.environ["TAG"][1:]
            if command == "assemble":
                assemble(dest, prefix, version)
            else:
                fetch(f"{prefix}-signed", dest, inventory(version))
        else:
            raise SystemExit("unknown stage")
