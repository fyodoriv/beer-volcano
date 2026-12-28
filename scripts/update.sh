#!/bin/bash
# Verify before extraction. Never run downloaded code or replace the running app.
set -euo pipefail
umask 077
repo=fyodoriv/beer-volcano
tag=$(gh api "repos/$repo/releases/latest" --jq 'select(.immutable and (.draft|not) and (.prerelease|not)) | .tag_name')
[[ "$tag" =~ ^v[0-9]+[.][0-9]+[.][0-9]+-build[.][0-9]+$ ]] || { echo 'No verified stable source release available.'; exit 1; }
sha=$(gh api "repos/$repo/commits/$tag" --jq '.sha')
[[ "$sha" =~ ^[a-f0-9]{40}$ ]] || exit 1
asset="Beer-Volcano-$tag-source.zip"
target="${1:-$HOME/Downloads}/Beer-Volcano-$tag"
[[ "$target" = /* ]] || target="$PWD/$target"
[[ ! -e "$target" && ! -L "$target" ]] || { echo "Already staged at $target. Choose another destination to recheck."; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
gh release download "$tag" -R "$repo" -D "$work" -p "$asset" -p SHA256SUMS
gh release verify-asset "$tag" "$work/$asset" -R "$repo"
gh attestation verify "$work/$asset" --repo "$repo" --deny-self-hosted-runners \
  --signer-workflow "$repo/.github/workflows/ci.yml" --source-digest "$sha" --source-ref refs/heads/main
bash "$(dirname "$0")/bv" verify "$work" "$asset" "$target" "$sha"
printf 'Verified %s at %s\nReview the source and follow INSTALL.md before installing.\n' "$tag" "$target"
