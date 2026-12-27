#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/doctor.sh
bash scripts/history.sh
python3 tests/privacy.py
python3 tests/docs.py
python3 tests/test_onboarding.py
python3 tests/test_delivery.py
python3 tests/test_requests.py
bash scripts/offline.sh
bash scripts/build.sh
python3 scripts/package.py
