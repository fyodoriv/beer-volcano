#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $(git rev-parse --is-shallow-repository) != false ]]; then
  echo 'Fetch full history before running the privacy gate.'
  exit 1
fi
git fsck --strict --full --no-dangling
# GitHub creates a disposable merge for PR tests. Check both parents and
# every other commit. Keep the temporary tree in the full secret scan.
synthetic=""
if [[ ${GITHUB_EVENT_NAME:-} == pull_request && ${GITHUB_REF:-} =~ ^refs/pull/[0-9]+/merge$ ]]; then
  synthetic=$(git rev-parse HEAD)
  test "$synthetic" = "$GITHUB_SHA"
  git rev-parse --verify HEAD^2 >/dev/null
fi
# Orca keeps local snapshot commits under refs/orca/checkpoints. No normal push
# sends them, so this rule alone leaves them out. Other checks read every ref.
left_out=$(git for-each-ref refs/orca/checkpoints/ | awk 'END { print NR }')
echo "Email rule left out $left_out refs under refs/orca/checkpoints/."
git log --exclude='refs/orca/checkpoints/*' --all HEAD --format='%H %ae%n%H %ce' | awk -v synthetic="$synthetic" '
  $1 == synthetic { next }
  NF != 2 || ($2 !~ /@(users[.])?noreply[.]github[.]com$/ && $2 !~ /^noreply@github[.]com$/) { bad=1 }
  END { if(bad){ print "Use a GitHub private email alias for commits." ; exit 1 } }'
gitleaks git . --log-opts="--all HEAD --full-history" --redact --no-banner --log-level error
echo "PASS Git integrity, private author aliases and redacted full-history scan"
