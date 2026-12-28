#!/bin/bash
set -euo pipefail
[[ $(uname -ms) == "Darwin arm64" ]] || { echo "Use an Apple silicon Mac."; exit 1; }
[[ -x /Applications/Docker.app/Contents/Resources/bin/docker && -S "$HOME/.docker/run/docker.sock" ]] || { echo "Start Docker Desktop in Applications."; exit 1; }
for tool in xcrun cargo rustc /usr/bin/sqlite3; do
  command -v "$tool" >/dev/null || { echo "Install $tool for source builds."; exit 1; }
done
echo "PASS Mac, Docker Desktop socket and build tools"
