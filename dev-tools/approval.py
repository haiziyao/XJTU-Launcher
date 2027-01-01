"""Verify a desktop main push against GitHub's PR and review records."""

import argparse
import json
import os
from pathlib import Path
import subprocess

OWNER = "haiziyao"
REPO = OWNER + "/XJTU-Launcher"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def check_merge(pr, sha, parents, actor, reviews):
    require(pr["merged"] and pr["merge_commit_sha"] == sha, "Unexpected merge commit")
    require(pr["merged_by"]["login"] == actor, "Push actor did not merge this PR")
    for side, branch in (("base", "main"), ("head", "dev")):
        ref = pr[side]
        require(ref["repo"]["full_name"] == REPO and ref["ref"] == branch,
                "Only upstream dev → main is accepted")
    require(parents == [pr["base"]["sha"], pr["head"]["sha"]],
            "Use Create a merge commit on the tested dev SHA")
    if actor == OWNER:
        return
    decisions = [review for review in reviews
                 if (review.get("user") or {}).get("login") == OWNER
                 and review["state"] in ("APPROVED", "DISMISSED", "CHANGES_REQUESTED")]
    require(decisions and decisions[-1]["state"] == "APPROVED"
            and decisions[-1]["commit_id"] == parents[1]
            and decisions[-1]["submitted_at"] <= pr["merged_at"],
            "Owner approval of this dev SHA is required before merging")


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def api(path, pages=False):
    command = ["gh", "api"]
    if pages:
        command += ["--paginate", "--slurp"]
    data = json.loads(subprocess.check_output([*command, f"repos/{REPO}/{path}"], timeout=60))
    return [item for page in data for item in page] if pages else data


def authorize(scope):
    sha, actor = os.environ["GITHUB_SHA"], os.environ["GITHUB_ACTOR"]
    require(os.environ["GITHUB_EVENT_NAME"] == "push"
            and os.environ["GITHUB_REPOSITORY"] == REPO
            and os.environ["GITHUB_REF"] == "refs/heads/main"
            and os.environ["GITHUB_TRIGGERING_ACTOR"] in (OWNER, actor),
            "Expected upstream main push, rerun by original actor or Owner")
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    require(not event["forced"] and git("rev-parse", "HEAD") == sha
            and api("git/ref/heads/main")["object"]["sha"] == sha,
            "Forced push or stale main SHA")
    if actor == OWNER and scope in ("docs", "tooling"):
        subprocess.run(["git", "merge-base", "--is-ancestor", event["before"], sha], check=True)
        return
    parents = git("show", "-s", "--format=%P", sha).split()
    require(len(parents) == 2 and parents[0] == event["before"],
            "Expected a single PR merge into main")
    prs = [p for p in api(f"commits/{sha}/pulls", pages=True)
           if p["merge_commit_sha"] == sha and p["base"]["ref"] == "main"]
    require(len(prs) == 1, "Missing or ambiguous PR for this merge")
    path = f"pulls/{prs[0]['number']}"
    reviews = [] if actor == OWNER else api(path + "/reviews?per_page=100", pages=True)
    check_merge(api(path), sha, parents, actor, reviews)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=("docs", "tooling", "app"))
    try:
        authorize(parser.parse_args().scope)
    except ValueError as error:
        raise SystemExit(str(error))
