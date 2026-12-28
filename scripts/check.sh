#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/doctor.sh
cargo test --locked
bash scripts/offline.sh
bash scripts/build.sh
scripts/bv package
