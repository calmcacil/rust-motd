"""Repository-scoped I/O shared by the gated workflow steps."""

import json
import os
from pathlib import Path
import re
import subprocess

from assets import VERSION, require, version_tuple

REPO = "calmcacil/rust-motd"
API = f"repos/{REPO}/"
WEB = f"https://github.com/{REPO}"


def guard():
    require(os.environ["GITHUB_REPOSITORY"] == REPO and os.environ["GITHUB_REF"] == "refs/heads/main",
            "protected main only")


def api(endpoint, method="GET", body=None):
    args = ["gh", "api", API + endpoint, "-X", method]
    if body is not None:
        args.extend(["--input", "-"])
    data = subprocess.check_output(args, input=json.dumps(body).encode() if body is not None else None)
    return json.loads(data) if data else None


def pages(endpoint, key=None):
    url = API + endpoint + ("&" if "?" in endpoint else "?") + "per_page=100"
    data = subprocess.check_output(["gh", "api", "--paginate", "--slurp", url])
    for page in json.loads(data):
        yield from page[key] if key else page


def output(**values):
    with open(os.environ["GITHUB_OUTPUT"], "a") as stream:
        for name, value in values.items():
            require("\n" not in str(value) and "\r" not in str(value), "invalid output")
            print(f"{name}={value}", file=stream)


def summary(message):
    print(message)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as stream:
        print(message, file=stream)


def stable():
    releases = {}
    for item in pages("releases"):
        tag = item["tag_name"]
        if item["draft"] or item["prerelease"] or not re.fullmatch("v" + VERSION, tag):
            continue
        require(tag not in releases, "duplicate stable release")
        if version_tuple(tag[1:]) >= (1, 0, 0):
            releases[tag] = item
    return releases


def current(tag):
    version = version_tuple(tag.removeprefix("v"))
    require(tag.startswith("v") and version >= (1, 0, 0), "invalid stable tag")
    releases = stable()
    latest = max((version_tuple(t[1:]) for t in releases), default=None)
    require(latest is None or latest <= version, "superseded by a newer stable release")
    require(latest or version == (1, 0, 0), "bootstrap must be v1.0.0")
    return releases.get(tag)


def pinned_tag(tag, sha, *, create=False):
    require(re.fullmatch("v" + VERSION, tag) and re.fullmatch("[0-9a-f]{40}", sha), "bad tag or SHA")
    refs = [r for r in api(f"git/matching-refs/tags/{tag}") if r["ref"] == "refs/tags/" + tag]
    if not refs and create:
        api("git/refs", "POST", {"ref": "refs/tags/" + tag, "sha": sha})
        return pinned_tag(tag, sha)
    require(len(refs) == 1, "missing or ambiguous release tag")
    obj = refs[0]["object"]
    while obj["type"] == "tag":
        obj = api("git/tags/" + obj["sha"])["object"]
    require(obj["type"] == "commit" and obj["sha"] == sha, "release tag targets another commit")


def public_download(url, path):
    subprocess.run(["curl", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "5",
                    "--fail", "--silent", "--show-error", "--location", "--max-time", "120",
                    "--output", Path(path), url], check=True)
