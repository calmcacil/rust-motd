"""Validate release inputs against GitHub, not the dispatch payload alone."""

import base64
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

from assets import VERSION, require
from github import REPO, api, current, guard, output, pages, pinned_tag, stable, summary


def read(sha, path):
    data = api(f"contents/{path}?ref={sha}")
    return base64.b64decode(data["content"]).decode()


def green(sha, event):
    runs = pages(f"actions/workflows/ci.yml/runs?event={event}&head_sha={sha}", "workflow_runs")
    run = next(runs, None)
    require(run and run["path"] == ".github/workflows/ci.yml" and run["head_sha"] == sha and
            run["head_repository"]["full_name"] == REPO and run["conclusion"] == "success" and
            (event == "pull_request" or run["head_branch"] == "main"), "no successful exact CI run")
    jobs = pages(f"actions/runs/{run['id']}/jobs", "jobs")
    require([job["conclusion"] for job in jobs if job["name"] == "Required"] == ["success"],
            "missing or unsuccessful CI / Required")
    return run["id"]


def release_pr(sha, merged):
    for pr in pages(f"commits/{sha}/pulls"):
        if (pr["base"]["ref"] != "main" or not pr["head"]["repo"] or
                pr["head"]["repo"]["full_name"] != REPO or
                not pr["head"]["ref"].startswith("release-please--branches--main") or
                pr["user"]["login"] != os.environ["RELEASE_APP_LOGIN"]):
            continue
        if merged and pr["merged_at"] and pr["merge_commit_sha"] == sha:
            return pr
        if not merged and pr["state"] == "open" and pr["head"]["sha"] == sha:
            return pr
    return None


def resolve(sha, tag, mode):
    require(mode in ("publish", "recover", "rehearse") and re.fullmatch("[a-f0-9]{40}", sha),
            "invalid mode or SHA")
    published = current(tag)
    production = mode != "rehearse"
    require(not production or os.getenv("RELEASE_MODE") == "publish", "preparation-only mode")
    pr = release_pr(sha, merged=True)
    if pr:
        require(api(f"compare/{sha}...main")["status"] in ("identical", "ahead"), "not main history")
        green(sha, "push")
    else:
        require(not production, "merged release PR required")
        pr = release_pr(sha, merged=False)
        require(pr and not pr["draft"], "expected reviewed release PR")
        green(sha, "pull_request")
    reviews = {}
    for r in pages(f"pulls/{pr['number']}/reviews"):
        if r["state"] != "COMMENTED":
            reviews[r["user"]["login"]] = r
    owner = REPO.split("/")[0]
    approval = reviews.get(owner)
    head = pr["head"]["sha"]
    require(approval and approval["state"] == "APPROVED" and approval["commit_id"] == head and
            (not pr["merged_at"] or approval["submitted_at"] <= pr["merged_at"]),
            f"{owner} must approve the current head of release PR #{pr['number']} before merge")
    require(all(r["state"] != "CHANGES_REQUESTED" for r in reviews.values()),
            "release PR has unresolved change requests")
    commit = api("commits/" + sha)["commit"]
    if sha != head:
        require(commit["tree"]["sha"] == api("commits/" + head)["commit"]["tree"]["sha"],
                "merged release differs from the approved tree")
    version = tag[1:]
    manifest = json.loads(read(sha, "release/manifest.json"))
    if production:
        require(json.loads(read("main", "release/manifest.json")) == manifest, "stale manifest")
    cargo = tomllib.loads(read(sha, "Cargo.toml"))["workspace"]
    locked = tomllib.loads(read(sha, "Cargo.lock"))["package"]
    members = {"motd": "rust-motd", "protocol": "motd-protocol",
               "status-agent": "motd-status-agent", "drive-health": "motd-drive-health"}
    require(manifest == {".": version} and cargo["package"]["version"] == version
            and sorted(cargo["members"]) == sorted(members)
            and sorted((p["name"], p["version"]) for p in locked if "source" not in p)
            == sorted((name, version) for name in members.values()),
            "manifest, Cargo.toml and lock must agree")
    for folder, name in members.items():
        member = tomllib.loads(read(sha, f"{folder}/Cargo.toml"))["package"]
        require(member["name"] == name and member["version"] == {"workspace": True},
                f"{folder} must inherit the workspace version")
    require(read(sha, "release/public.pem") == Path("release/public.pem").read_text(), "key drift")
    require(read(sha, "CHANGELOG.md").strip(), "missing release notes")
    if mode == "recover" or published:
        pinned_tag(tag, sha)
    epoch = subprocess.check_output(["date", "-d", commit["committer"]["date"], "+%s"], text=True).strip()
    output(sha=sha, tag=tag, epoch=epoch, public="yes" if published else "no")
    summary(f"Resolved {tag} at {sha} from reviewed PR #{pr['number']} ({mode}).")


def prepare():
    sha = api("git/ref/heads/main")["object"]["sha"]
    require(sha == os.environ["GITHUB_SHA"], "main moved")
    run_id = green(sha, "push")
    if os.environ["GITHUB_EVENT_NAME"] == "workflow_run":
        run = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())["workflow_run"]
        require(run["id"] == run_id and run["head_sha"] == sha and run["event"] == "push" and
                run["head_repository"]["full_name"] == REPO, "stale CI completion")
    if release_pr(sha, merged=True):
        version = json.loads(read(sha, "release/manifest.json"))["."]
        require(re.fullmatch(VERSION, version), "invalid release version")
        output(action="dispatch", sha=sha, tag="v" + version)
        return
    # Allow explicit bootstrap after the activation-only commit, never a second bootstrap.
    if os.environ["GITHUB_EVENT_NAME"] == "workflow_dispatch" and not json.loads(read(sha, "release/manifest.json")):
        require(not stable(), "missing release history in manifest")
        output(action="prepare")
        return
    commit = api(f"commits/{sha}")
    message = commit["commit"]["message"]
    kind = re.match(r"(feat|fix|perf|refactor|build)(?:\([^()]+\))?!?: ", message)
    breaking = re.search(r"^\w+(?:\([^()]+\))?!: |^BREAKING[ -]CHANGE: ", message, re.M)
    if not breaking and (not kind or (kind[1] == "build" and not any(
            f["filename"].startswith(("Cargo.", "motd/", "status-agent/", "drive-health/", "protocol/",
                                      "packaging/", "release/debs.py", "tools/build-arch", "mise.toml"))
            for f in commit["files"]))):
        summary("No release-bearing main change.")
        return
    output(action="prepare")


def reconcile():
    # The independent publisher does not manage PR labels. Release Please declines
    # new PRs while the previous merge still carries its pending label.
    require(api("git/ref/heads/main")["object"]["sha"] == os.environ["GITHUB_SHA"], "main moved")
    manifest = json.loads(read("main", "release/manifest.json"))
    if not manifest:
        return
    tag = "v" + manifest["."]
    require(current(tag), "previous release still awaiting publication")
    sha = api(f"commits/{tag}")["sha"]
    pr = release_pr(sha, merged=True)
    require(pr, "cannot identify previous release PR")
    if any(label["name"] == "autorelease: pending" for label in pr["labels"]):
        api(f"issues/{pr['number']}/labels/autorelease%3A%20pending", "DELETE")


if __name__ == "__main__":
    guard()
    if sys.argv[1] == "prepare":
        prepare()
    elif sys.argv[1] == "reconcile":
        reconcile()
    elif sys.argv[1] == "resolve":
        resolve(os.environ["SHA"], os.environ["TAG"], os.environ["MODE"])
    elif sys.argv[1] == "tag":
        require(os.environ["RELEASE_MODE"] == "publish", "production disabled")
        current(os.environ["TAG"])
        pinned_tag(os.environ["TAG"], os.environ["SHA"], create=True)
    elif sys.argv[1] == "check-tag":
        pinned_tag(os.environ["TAG"], os.environ["SHA"])
    else:
        raise SystemExit("unknown release gate")
