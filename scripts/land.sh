#!/bin/bash
# Land a reviewed pull request on main by fast-forward. This never forces.
# Usage: scripts/land.sh [--dry-run] <pr-number> <reviewed-commit-sha>
set -euo pipefail
cd "$(dirname "$0")/.."
dry=false
if [[ ${1:-} == --dry-run ]]; then dry=true; shift; fi
[[ $# == 2 && $1 =~ ^[0-9]+$ && $2 =~ ^[0-9a-f]{40}$ ]] ||
  { echo "Usage: scripts/land.sh [--dry-run] <pr-number> <full-reviewed-commit-sha>" >&2; exit 2; }
pr=$1 reviewed=$2
refuse() { echo "Refused: $*" >&2; exit 1; }
# Every job that runs on a pull request. A test keeps this equal to ci.yml.
required='["Source and history","Apple silicon build","Windows x64 desktop","Windows controller on Linux x64","Service image pins"]'

info=$(gh pr view "$pr" --json state,isDraft,baseRefName,headRefOid)
[[ $(jq -r .state <<<"$info") == OPEN ]] || refuse "pull request $pr is not open"
[[ $(jq -r .isDraft <<<"$info") == false ]] || refuse "pull request $pr is a draft"
[[ $(jq -r .baseRefName <<<"$info") == main ]] || refuse "the base branch is not main"
head=$(jq -r .headRefOid <<<"$info")
[[ $head == "$reviewed" ]] || refuse "the head is $head, not the reviewed commit; review it again"

runs=$(gh api --paginate "repos/{owner}/{repo}/commits/$head/check-runs?per_page=100")
jq -se --argjson required "$required" '
  [.[].check_runs[]] as $runs
  | all($runs[]; .status == "completed" and (.conclusion | IN("success", "neutral", "skipped")))
    and all($required[]; . as $name
      | any($runs[]; .name == $name and .app.slug == "github-actions" and .conclusion == "success"))
  ' <<<"$runs" >/dev/null || refuse "checks are not all green on $head"
statuses=$(gh api "repos/{owner}/{repo}/commits/$head/status")
jq -e '.total_count == 0 or .state == "success"' <<<"$statuses" >/dev/null ||
  refuse "a commit status is not green on $head"

git fetch --quiet --no-tags origin refs/heads/main
base=$(git rev-parse FETCH_HEAD)
git fetch --quiet --no-tags origin "refs/pull/$pr/head"
[[ $(git rev-parse FETCH_HEAD) == "$head" ]] || refuse "the branch moved; review it again"
[[ $head != "$base" ]] && git merge-base --is-ancestor "$base" "$head" ||
  refuse "not a fast-forward; rebase on main and wait for new checks"
merges=$(git rev-list --merges "$base..$head")
[[ -z $merges ]] || refuse "the branch has a merge commit; main keeps a linear history"
# The same rule as scripts/history.sh, applied before the commits reach main.
# The brackets keep an empty address from being lost as a blank last line.
emails=$(git log --format='<%ae>%n<%ce>' "$base..$head")
alias='^<([^@<>]+@(users[.])?noreply[.]github[.]com|noreply@github[.]com)>$'
while IFS= read -r email; do
  [[ $email =~ $alias ]] ||
    refuse "an author or committer email is not a GitHub noreply alias"
done <<<"$emails"

if [[ $dry == true ]]; then
  echo "Dry run: would push $head to main (now $base)."
  exit 0
fi
git push --no-follow-tags origin "$head:refs/heads/main"
echo "Landed $head on main."
