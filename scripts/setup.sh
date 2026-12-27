#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if command -v heavy-run >/dev/null; then
    heavy-run --browser bash scripts/build.sh
else
    bash scripts/build.sh
fi
cat build/latest
bash scripts/doctor.sh
