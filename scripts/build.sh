#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
mkdir -p build
folder=$(mktemp -d "$PWD/build/beta.XXXXXX")
app="$folder/Pastafarian Play.app"
bundle="$app/Contents"
mkdir -p "$bundle"/{MacOS,Resources}
cp app/Info.plist "$bundle/"
python3 scripts/pins.py > "$bundle/Resources/images.json"
cp resources/{panel.html,setup.py,Guide.html,Requests.html,title.js,requests_bridge.py} "$bundle/Resources/"
python3 scripts/icons.py "$bundle/Resources"
xcrun swiftc -swift-version 5 -target arm64-apple-macos13 -O -whole-module-optimization -file-prefix-map "$PWD"=. app/Session.swift app/PlexWindow.swift app/main.swift -o "$bundle/MacOS/PastafarianPlay"
strip -x "$bundle/MacOS/PastafarianPlay"
chmod -R u+rwX,go+rX "$app"
codesign --force --sign - --options runtime "$app"
codesign --verify --deep --strict "$app"
printf '%s\n' "$app" > build/latest
"$bundle/MacOS/PastafarianPlay" --check-ui
"$bundle/MacOS/PastafarianPlay" --check-requests
