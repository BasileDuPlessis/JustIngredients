#!/usr/bin/env bash
# Builds the iOS app (debug, staging) and runs it on an iPhone simulator. Needs the library
# from scripts/build-ios.sh. macOS only.
#   ./scripts/run-ios-sim.sh                         # staging
#   ./scripts/run-ios-sim.sh http://127.0.0.1:8787   # scripts/fake-server.py (build-ios.sh --dev-http)
# SIMULATOR names the device ("iPhone 18 Pro" by default).
set -euo pipefail
cd "$(dirname "$0")/../apps/ios"

if [ ! -d generated/Shared/Shared.xcframework ]; then
    echo "❌ No library: run scripts/build-ios.sh first" >&2
    exit 1
fi
device="${SIMULATOR:-iPhone 18 Pro}"
build_args=()
if [ -n "${1:-}" ]; then
    build_args+=("SERVER=$1")
fi

xcodegen generate --quiet
# Signed to run locally (no team): the Keychain refuses an unsigned app.
xcodebuild -project JustIngredients.xcodeproj -scheme JustIngredients -configuration Debug \
    -destination "platform=iOS Simulator,name=$device" -derivedDataPath build \
    -quiet ${build_args[@]+"${build_args[@]}"} build

xcrun simctl boot "$device" 2>/dev/null || true
open -a Simulator 2>/dev/null || true
xcrun simctl install "$device" build/Build/Products/Debug-iphonesimulator/JustIngredients.app
xcrun simctl launch --terminate-running-process "$device" com.justingredients.app
echo "✅ JustIngredients on $device"
