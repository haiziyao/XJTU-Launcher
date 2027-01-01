"""Approval tests use only synthetic GitHub records."""

import json
from pathlib import Path
from unittest import TestCase
from unittest.mock import patch

import approval


def branch(ref, sha):
    return {"repo": {"full_name": approval.REPO}, "ref": ref, "sha": sha}


class ApprovalTest(TestCase):
    def setUp(self):
        self.pr = {
            "merged": True, "merge_commit_sha": "merge",
            "merged_by": {"login": "developer"}, "merged_at": "2026-01-01T12:00:00Z",
            "head": branch("dev", "tested"), "base": branch("main", "before"),
        }
        self.review = {"user": {"login": approval.OWNER}, "state": "APPROVED",
                       "commit_id": "tested", "submitted_at": "2026-01-01T11:59:59Z"}

    def check(self, *reviews):
        approval.check_merge(self.pr, "merge", ["before", "tested"],
                             self.pr["merged_by"]["login"], reviews)

    def test_owner_merge(self):
        self.pr["merged_by"]["login"] = approval.OWNER
        self.check()

    def test_current_sha_approval(self):
        self.check(self.review)
        self.check(self.review, dict(self.review, state="COMMENTED"))
        with self.assertRaises(ValueError):
            self.check()
        for change in ({"commit_id": "old"}, {"user": {"login": "developer"}},
                       {"submitted_at": "2026-01-01T12:00:01Z"}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.check(dict(self.review, **change))
        for state in ("DISMISSED", "CHANGES_REQUESTED"):
            with self.assertRaises(ValueError):
                self.check(self.review, dict(self.review, state=state))

    def test_wrong_source(self):
        for head in (branch("dev", "new"), branch("topic", "tested"),
                     dict(branch("dev", "tested"), repo={"full_name": "fork/repo"})):
            self.pr["head"] = head
            with self.assertRaises(ValueError):
                self.check(self.review)

    @patch.dict("os.environ", GITHUB_ACTOR=approval.OWNER, GITHUB_TRIGGERING_ACTOR=approval.OWNER,
                GITHUB_SHA="tip", GITHUB_REF="refs/heads/main", GITHUB_REPOSITORY=approval.REPO,
                GITHUB_EVENT_NAME="push", GITHUB_EVENT_PATH="push.json")
    @patch.object(Path, "read_text", return_value=json.dumps({"forced": False, "before": "base"}))
    @patch("approval.api", return_value={"object": {"sha": "tip"}})
    @patch("approval.git", return_value="tip")
    @patch("approval.subprocess.run")
    def test_maintenance_only_fast_forward(self, run, git, api, event):
        approval.authorize("docs")
        approval.authorize("tooling")
        run.assert_called_with(["git", "merge-base", "--is-ancestor", "base", "tip"], check=True)
        with self.assertRaises(ValueError):
            approval.authorize("app")
        api.return_value = {"object": {"sha": "new-tip"}}
        with self.assertRaises(ValueError):
            approval.authorize("docs")


class MergeScriptTest(TestCase):
    def test_owner_bypass_requires_green_checks_and_known_head(self):
        import os
        import subprocess
        import tempfile

        script = Path(__file__).resolve().with_name("merge.sh")
        with tempfile.TemporaryDirectory() as temp:
            fake = Path(temp, "gh")
            fake.write_text("""#!/bin/sh
case "$1 $2" in
  'api user') echo haiziyao ;;
  'api repos/haiziyao/XJTU-Launcher/pulls/1')
    echo "main haiziyao/XJTU-Launcher dev $HEAD_SHA open false true $AUTHOR base" ;;
  'pr checks') echo "$GREEN" ;;
  'pr merge') echo "$@" ;;
  *) exit 2 ;;
esac
""")
            fake.chmod(0o755)
            sha = "1" * 40
            env = dict(os.environ, PATH=temp + os.pathsep + os.environ["PATH"],
                       GITHUB_ACTIONS="", AUTHOR=approval.OWNER, HEAD_SHA=sha, GREEN="true")

            def run(**changes):
                return subprocess.run(["bash", str(script), "1", sha], env=dict(env, **changes),
                                      text=True, capture_output=True)

            result = run()
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("--admin --match-head-commit " + sha, result.stdout)
            self.assertNotIn("--admin", run(AUTHOR="developer").stdout)
            for change in ({"GREEN": "false"}, {"HEAD_SHA": "2" * 40}, {"GITHUB_ACTIONS": "true"}):
                result = run(**change)
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn("pr merge", result.stdout)
