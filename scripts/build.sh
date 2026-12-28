#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
mkdir -p build
folder=$(mktemp -d "$PWD/build/beta.XXXXXX")
app="$folder/Beer Volcano.app"
bundle="$app/Contents"
mkdir -p "$bundle"/{MacOS,Resources}
cp app/Info.plist "$bundle/"
cp resources/{images.json,panel.html,Guide.html,Requests.html,title.js} "$bundle/Resources/"
scripts/bv icons "$bundle/Resources"
xcrun swiftc -swift-version 5 -target arm64-apple-macos13 -O -whole-module-optimization -file-prefix-map "$PWD"=. app/Session.swift app/PlexWindow.swift app/main.swift -o "$bundle/MacOS/BeerVolcano"
bash scripts/core.sh "$bundle/MacOS"
strip -x "$bundle/MacOS/BeerVolcano"
chmod -R u+rwX,go+rX "$app"
codesign --force --sign - --options runtime "$app"
codesign --verify --deep --strict "$app"
printf '%s\n' "$app" > build/latest
"$bundle/MacOS/BeerVolcano" --check-ui
"$bundle/MacOS/BeerVolcano" --check-requests
