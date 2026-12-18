#!/usr/bin/env bash
# The iOS UI test against scripts/fake-server.py, on a simulator. Builds the library with
# dev-http first unless --no-lib. macOS only. SIMULATOR names the device.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" != --no-lib ]; then
    ./scripts/build-ios.sh --dev-http
fi
device="${SIMULATOR:-iPhone 18 Pro}"
port=8787

python3 -I scripts/fake-server.py "$port" > /dev/null 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT

cd apps/ios
xcodegen generate --quiet
xcodebuild -project JustIngredients.xcodeproj -scheme JustIngredients \
    -destination "platform=iOS Simulator,name=$device" -derivedDataPath build \
    -quiet SERVER="http://127.0.0.1:$port" test
echo "✅ iOS UI test"
