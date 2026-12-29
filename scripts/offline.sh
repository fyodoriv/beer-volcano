#!/bin/bash
set -euo pipefail
mkdir -p build/test
scripts/bv pins > build/test/images.json
bash scripts/core.sh build/test
xcrun swiftc -swift-version 5 -DTEST app/Session.swift tests/main.swift -o build/test/offline
if [[ ${1:-} != --spec-only ]]; then
    cargo build --locked --quiet --target-dir target --bin bv-core
    cp target/debug/bv-core build/test/language-test
fi
build/test/offline "$@"
