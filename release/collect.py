"""Collect only signed release packages. Prior Pages content is inventory evidence only."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from assets import (ARCHIVES, COLLECTORS, PUBLIC, TARGETS, digest, inventory, manifests, packages as package_names,
                    package, require, verify_manifest)
from github import REPO, WEB, api, guard, output, pages, public_download, stable, summary

SITE = "https://calmcacil.github.io/rust-motd"


def trigger():
    event = os.environ["GITHUB_EVENT_NAME"]
    if event == "workflow_dispatch":
        return
    require(os.environ["APT_MODE"] == "refresh", "scheduled refresh disabled")
    if event == "schedule":
        return
    require(event == "workflow_run", "unsupported trigger")
    source = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())["workflow_run"]
    run = api(f"actions/runs/{source['id']}")
    require(run["workflow_id"] == api("actions/workflows/publish-release.yml")["id"] and
            run["path"] == ".github/workflows/publish-release.yml" and run["event"] == "workflow_dispatch"
            and run["head_branch"] == "main" and run["head_repository"]["full_name"] == REPO and
            run["conclusion"] == "success", "unexpected publication source")
    jobs = pages(f"actions/runs/{run['id']}/jobs", "jobs")
    if not any(j["name"] == "Upload" and j["conclusion"] == "success" for j in jobs):
        summary("No new publication; skipping APT refresh.")
        raise SystemExit(0)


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


def collect():
    releases = stable()
    require(releases and api("releases/latest")["tag_name"] in releases, "no public stable releases")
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
    if os.environ["APT_MODE"] != "initial":
        with tempfile.TemporaryDirectory() as temp:
            retained(Path(temp), packages)
    summary(f"Authenticated {len(packages)} packages across {len(releases)} releases.")


if __name__ == "__main__":
    guard()
    require(os.environ["APT_MODE"] in ("initial", "refresh"), "APT deployment disabled")
    trigger()
    collect()
    output(ready="yes")
