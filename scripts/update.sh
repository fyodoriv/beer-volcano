#!/bin/bash
# Verify before extraction. Never run downloaded code or replace the running app.
set -euo pipefail
umask 077
repo=fyodoriv/pastafarian-play
tag=$(gh api "repos/$repo/releases/latest" --jq 'select(.immutable and (.draft|not) and (.prerelease|not)) | .tag_name')
[[ "$tag" =~ ^v[0-9]+[.][0-9]+[.][0-9]+-build[.][0-9]+$ ]] || { echo 'No verified stable source release available.'; exit 1; }
sha=$(gh api "repos/$repo/commits/$tag" --jq '.sha')
[[ "$sha" =~ ^[a-f0-9]{40}$ ]] || exit 1
asset="Pastafarian-Play-$tag-source.zip"
target="${1:-$HOME/Downloads}/Pastafarian-Play-$tag"
[[ ! -e "$target" && ! -L "$target" ]] || { echo "Already staged at $target. Choose another destination to recheck."; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
gh release download "$tag" -R "$repo" -D "$work" -p "$asset" -p SHA256SUMS
gh release verify-asset "$tag" "$work/$asset" -R "$repo"
gh attestation verify "$work/$asset" --repo "$repo" --deny-self-hosted-runners \
  --signer-workflow "$repo/.github/workflows/ci.yml" --source-digest "$sha" --source-ref refs/heads/main
python3 - "$work" "$asset" "$target" "$sha" <<'PY'
import hashlib, pathlib, stat, sys, zipfile
work, asset, target, sha = sys.argv[1:]
source = pathlib.Path(work) / asset
digest = hashlib.sha256(source.read_bytes()).hexdigest()
if (digest + "  " + asset) not in (source.parent / "SHA256SUMS").read_text().splitlines():
    raise SystemExit("Release checksum mismatch")
with zipfile.ZipFile(source) as archive:
    if archive.comment.decode() != sha or archive.testzip():
        raise SystemExit("Commit or archive mismatch")
    for entry in archive.infolist():
        parts = pathlib.PurePosixPath(entry.filename)
        if parts.is_absolute() or ".." in parts.parts or stat.S_ISLNK(entry.external_attr >> 16):
            raise SystemExit("Unexpected archive entry")
    pathlib.Path(target).mkdir(mode=0o700)
    archive.extractall(target)
PY
printf 'Verified %s at %s\nReview the source and follow INSTALL.md before installing.\n' "$tag" "$target"
