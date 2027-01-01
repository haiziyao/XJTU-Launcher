#!/usr/bin/env bash
# Owner-only release operation. Never call from Actions.
set -euo pipefail
repo=haiziyao/XJTU-Launcher
[[ $# == 2 && $1 =~ ^[1-9][0-9]*$ && $2 =~ ^[0-9a-f]{40}$ ]] || {
  echo 'Usage: dev-tools/merge.sh PR_NUMBER REVIEWED_FULL_SHA' >&2; exit 2;
}
[[ -z "${GITHUB_ACTIONS:-}" && "$(gh api user --jq .login)" == haiziyao ]] || {
  echo 'Only the repository owner may run this command locally.' >&2; exit 1;
}
get_target() {
  gh api "repos/$repo/pulls/$1" --jq '[.base.ref,.head.repo.full_name,.head.ref,.head.sha,.state,(.draft|tostring),(.mergeable|tostring),.user.login,.base.sha] | join(" ")'
}
target=$(get_target "$1")
[[ "$target" == "main $repo dev $2 open false true "* ]] || {
  echo 'Check the PR route, mergeability and reviewed SHA.' >&2; exit 1;
}
ready=$(gh pr checks "$1" -R "$repo" --required --json name,bucket --jq '
  (all(.[]; .bucket == "pass")) and
  (any(.[]; .name == "dev-only")) and
  (any(.[]; .name == "desktop-required"))')
[[ "$ready" == true && "$(get_target "$1")" == "$target" ]] || {
  echo 'Required checks incomplete or PR changed. Verify the current SHA.' >&2; exit 1;
}
# GitHub does not permit owners to approve their own PR.
if [[ "$target" == *" true haiziyao "* ]]; then
  gh pr merge "$1" -R "$repo" --merge --admin --match-head-commit "$2"
else
  gh pr merge "$1" -R "$repo" --merge --match-head-commit "$2"
fi
