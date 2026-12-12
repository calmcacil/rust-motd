"""Resume a draft without overwriting assets. Verify public releases read-only."""

import filecmp
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from assets import EXECUTABLES, PUBLIC, digest, inventory, regular, require, verify
from gates import read
from github import API, WEB, api, current, guard, pages, pinned_tag, public_download, summary


def missing_files(version, directory, staged):
    missing = inventory(version)
    for path in directory.iterdir():
        regular(path)
        require(path.name in missing, f"unexpected asset: {path.name!r}")
        require(filecmp.cmp(path, staged / path.name, shallow=False),
                f"{path.name} differs; refusing overwrite")
        missing.remove(path.name)
    return missing


def resume_local(version, staged, directory, public):
    verify(version, staged, public)
    directory.mkdir(exist_ok=True)
    for name in sorted(missing_files(version, directory, staged)):
        with (directory / name).open("xb") as out, (staged / name).open("rb") as src:
            shutil.copyfileobj(src, out)
        if name in EXECUTABLES:
            (directory / name).chmod(0o755)
    verify(version, directory, public)


def download(release, tag, directory, staged=None, partial=False):
    expected = inventory(tag[1:])
    for item in pages(f"releases/{release['id']}/assets"):
        name = item["name"]
        require(name in expected and item["state"] == "uploaded", "unexpected or incomplete asset")
        expected.remove(name)
        path = directory / name
        if release["draft"]:
            with path.open("xb") as stream:
                subprocess.run(["gh", "api", API + f"releases/assets/{item['id']}",
                                "-H", "Accept: application/octet-stream"], stdout=stream, check=True)
        else:
            url = f"{WEB}/releases/download/{tag}/{name}"
            require(item["browser_download_url"] == url, "public asset path mismatch")
            public_download(url, path)
        if name in EXECUTABLES:
            path.chmod(0o755)
    if staged:
        expected = missing_files(tag[1:], directory, staged)
    if not partial:
        verify(tag[1:], directory, PUBLIC)
    return expected


def release_notes(tag, changelog, license_text):
    sections = re.split(r"(?m)^## ", changelog)
    require(len(sections) > 1 and re.match(r"\[?v?" + re.escape(tag[1:]) + r"(?:\]|\s|$)", sections[1]),
            "changelog missing version heading")
    return f"## {sections[1].strip()}\n\n## License\n\n```text\n{license_text.strip()}\n```"


def draft(tag, sha, staged):
    verify(tag[1:], staged, PUBLIC)
    notes = release_notes(tag, read(sha, "CHANGELOG.md"), read(sha, "LICENSE"))
    matches = [r for r in pages("releases") if r["tag_name"] == tag]
    if not matches:
        matches = [api("releases", "POST", dict(tag_name=tag, target_commitish=sha, name=tag,
                                               body=notes, draft=True, prerelease=False))]
    release = matches[0]
    require(len(matches) == 1 and release["draft"] and not release["prerelease"] and
            release["body"].replace("\r\n", "\n") == notes, "conflicting draft or notes")
    with tempfile.TemporaryDirectory() as temp:
        missing = download(release, tag, Path(temp), staged, partial=True)
    for name in sorted(missing):
        url = f"https://uploads.github.com/{API}releases/{release['id']}/assets?name={name}"
        subprocess.run(["gh", "api", url, "-X", "POST", "-H", "Content-Type: application/octet-stream",
                        "--input", staged / name, "--silent"], check=True)
    with tempfile.TemporaryDirectory() as temp:
        download(release, tag, Path(temp), staged)
    pinned_tag(tag, sha)
    require(not current(tag), "release already public")
    api(f"releases/{release['id']}", "PATCH", dict(draft=False, prerelease=False, make_latest="true"))


def confirm(tag, sha):
    pinned_tag(tag, sha)
    release = current(tag)
    require(release and api("releases/latest")["id"] == release["id"] and
            api(f"releases/tags/{tag}")["id"] == release["id"] and
            release["html_url"] == f"{WEB}/releases/tag/{tag}", "stable API mismatch")
    with tempfile.TemporaryDirectory() as temp:
        download(release, tag, Path(temp))
        hashes = "\n".join(f"{digest(path)}  {path.name}" for path in sorted(Path(temp).iterdir()))
    summary(f"Verified {release['html_url']} at {sha}\n\n```\n{hashes}\n```")


if __name__ == "__main__":
    if sys.argv[1] == "resume-local":
        resume_local(sys.argv[2], *map(Path, sys.argv[3:]))
        raise SystemExit(0)
    guard()
    tag, sha = os.environ["TAG"], os.environ["SHA"]
    pinned_tag(tag, sha)
    if sys.argv[1] == "upload":
        require(os.environ["RELEASE_MODE"] == "publish", "production disabled")
        if not current(tag):
            draft(tag, sha, Path("dist"))
    else:
        require(sys.argv[1] == "confirm", "unknown publication stage")
    confirm(tag, sha)
