#!/bin/bash
# Pull one pinned image for CI and print the reference that worked.
# Usage: scripts/pull-image.sh [--as-pinned] <arm64|amd64> <name@sha256:digest>
# --as-pinned: the pinned name must also work after a registry fallback.
set -euo pipefail
as_pinned=false
if [[ ${1:-} == --as-pinned ]]; then as_pinned=true; shift; fi
arch=${1:?architecture} ref=${2:?pinned image}
[[ $ref == *@sha256:* ]] || { echo "Image is not pinned: $ref" >&2; exit 1; }
source=$ref
for delay in 5 15 45 0; do
  if docker pull --quiet --platform "linux/$arch" "$source" >&2; then break; fi
  if [[ $delay == 0 ]]; then echo "Could not pull $ref" >&2; exit 1; fi
  # LinuxServer publishes identical manifests on Docker Hub.
  # Only the registry may change. Keep the exact SHA-256 digest.
  if [[ $source == lscr.io/linuxserver/* ]]; then source="docker.io/${source#lscr.io/}"; fi
  sleep "$delay"
done
found=$(docker image inspect "$source" --format '{{.Architecture}}')
[[ $found == "$arch" ]] || { echo "Wrong architecture for $ref: $found, not $arch" >&2; exit 1; }
if [[ $as_pinned == true && $source != "$ref" ]]; then
  # Compose asks for the pinned name. A tag under that name lets Docker's
  # containerd image store find the same digest without another download.
  docker tag "$source" "${ref%@*}:ci-fallback" >&2
  docker image inspect "$ref" >/dev/null || { echo "Docker cannot find $ref after the fallback" >&2; exit 1; }
fi
printf '%s\n' "$source"
