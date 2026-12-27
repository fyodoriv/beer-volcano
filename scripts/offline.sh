#!/bin/bash
set -euo pipefail
mkdir -p build/test
cp resources/{images.json,setup.py} build/test/
xcrun swiftc -swift-version 5 -DTEST app/Session.swift tests/main.swift -o build/test/offline
build/test/offline "$@"
