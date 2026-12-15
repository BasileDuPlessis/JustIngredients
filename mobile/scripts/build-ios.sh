#!/usr/bin/env bash
# The iOS XCFramework (device arm64, simulator arm64) with its local Swift package and the
# Swift types, in apps/ios/generated/ for the Xcode project (M8). macOS only.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "$(uname)" != Darwin ]; then
    echo "❌ The iOS build needs macOS and Xcode" >&2
    exit 1
fi
rustup target add aarch64-apple-ios aarch64-apple-ios-sim > /dev/null

./scripts/check-boltffi.sh
cargo run --quiet -p shared --bin codegen --features codegen -- -l swift -o apps/ios/generated
# IPHONEOS_DEPLOYMENT_TARGET comes from `[env]` in .cargo/config.toml
(cd crates/shared && boltffi pack apple --release --deny-skipped)
echo "✅ apps/ios/generated/Shared"
