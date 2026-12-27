#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $(git rev-parse --is-shallow-repository) != false ]]; then
  echo 'Fetch full history before running the privacy gate.'
  exit 1
fi
git fsck --strict --full --no-dangling
# Check metadata without printing any address. Include merge commits and tags.
git log --all HEAD --format='%ae%n%ce' | awk '
  !/@(users[.])?noreply[.]github[.]com$/ && $0 !~ /^noreply@github[.]com$/ { bad=1 }
  END { if(bad){ print "Use a GitHub private email alias for commits." ; exit 1 } }'
gitleaks git . --log-opts="--all HEAD --full-history" --redact --no-banner --log-level error
echo "PASS Git integrity, private author aliases and redacted full-history scan"
