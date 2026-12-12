"""Collect only signed release packages. Prior Pages content is inventory evidence only."""

import os
from pathlib import Path
import re
import subprocess
import tempfile

from assets import (ARCHIVES, COLLECTORS, PUBLIC, TARGETS, digest, inventory, manifests, packages as package_names,
                    package, require, verify_manifest)
from github import REPO, WEB, api, guard, pages, public_download, stable, summary

SITE = "https://calmcacil.github.io/rust-motd"


def trigger(tag):
    run = api(f"actions/runs/{os.environ['GITHUB_RUN_ID']}")
    require(run["head_branch"] == "main" and run["head_repository"]["full_name"] == REPO and
            run["event"] == os.environ["GITHUB_EVENT_NAME"], "unexpected APT run")
    if run["path"] == ".github/workflows/apt-pages.yml":
        require(not tag and run["event"] in ("workflow_dispatch", "schedule"), "unexpected APT trigger")
        return
    require(tag and run["path"] == ".github/workflows/publish-release.yml" and
            run["event"] == "workflow_dispatch", "unexpected publication source")
    jobs = pages(f"actions/runs/{run['id']}/jobs", "jobs")
    require(any(j["name"] == "Upload" and j["conclusion"] == "success" for j in jobs),
            "missing successful release upload")


def retained(directory, packages):
    fingerprint = os.environ["APT_SIGNING_FINGERPRINT"]
    require(re.fullmatch("[A-F0-9]{40}", fingerprint), "invalid APT fingerprint")
    keyring = directory / "public.gpg"
    signed = directory / "InRelease"
    public_download(f"{SITE}/rust-motd-archive-keyring.gpg", keyring)
    public_download(f"{SITE}/dists/stable/InRelease", signed)
    result = subprocess.run(["gpgv", "--keyring", keyring, "--status-fd", "2", "--output", "-", signed],
                            capture_output=True, text=True, check=True)
    valid = [line.split() for line in result.stderr.splitlines() if line.startswith("[GNUPG:] VALIDSIG ")]
    require(len(valid) == 1 and valid[0][-1] == fingerprint, "unexpected prior APT signer")
    for arch in TARGETS:
        path = f"main/binary-{arch}/Packages"
        index = directory / "Packages"
        public_download(f"{SITE}/dists/stable/{path}", index)
        require(re.findall(rf"(?m)^ ([0-9a-f]{{64}}) +[0-9]+ {path}$", result.stdout) == [digest(index)],
                "previous package list does not match signed Release")
        records = index.read_text().strip().split("\n\n")
        for record in records:
            fields = dict(line.split(": ", 1) for line in record.splitlines() if ": " in line)
            name = Path(fields["Filename"]).name
            require(name in packages and packages[name] == fields["SHA256"], f"lost or changed: {name!r}")


def collect(published_tag):
    releases = stable()
    require(releases and api("releases/latest")["tag_name"] in releases, "no public stable releases")
    require(not published_tag or published_tag in releases, f"missing public release: {published_tag}")
    dest = Path("packages")
    dest.mkdir()
    packages = {}
    for tag, release in releases.items():
        version = tag[1:]
        assets = list(pages(f"releases/{release['id']}/assets"))
        require(len(assets) == len(inventory(version)) and {a["name"] for a in assets if a["state"] == "uploaded"}
                == inventory(version), "incomplete public release")
        base = f"{WEB}/releases/download/{tag}"
        historic = PUBLIC.parent / "keys" / f"{tag}.pem"
        with tempfile.TemporaryDirectory() as temp:
            entries = {}
            for manifest in (ARCHIVES, COLLECTORS):
                for name in (manifest, manifest + ".sig"):
                    public_download(f"{base}/{name}", Path(temp) / name)
                entries.update(verify_manifest(Path(temp), manifest, manifests(version)[manifest],
                                               historic if historic.exists() else PUBLIC))
        for arch in TARGETS:
            for name in package_names(version, arch):
                public_download(f"{base}/{name}", dest / name)
                actual = digest(dest / name)
                require(actual == entries[name] and actual not in packages.values(), "wrong or duplicate package")
                package(dest / name, version, arch)
                packages[name] = actual
    with tempfile.TemporaryDirectory() as temp:
        retained(Path(temp), packages)
    summary(f"Authenticated {len(packages)} packages across {len(releases)} releases.")


if __name__ == "__main__":
    guard()
    require(os.environ["APT_MODE"] == "refresh", "APT refresh disabled")
    tag = os.environ.get("PUBLISHED_TAG")
    trigger(tag)
    collect(tag)
