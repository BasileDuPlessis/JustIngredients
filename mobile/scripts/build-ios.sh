#!/usr/bin/env bash
# The iOS XCFramework (device arm64, simulator arm64) with its local Swift package and the
# Swift types, in apps/ios/generated/ for the Xcode project (M8). macOS only.
# --dev-http: also accepts an http:// server (scripts/fake-server.py); never for a release.
set -euo pipefail
cd "$(dirname "$0")/.."

pack_args=(--release --deny-skipped)
case "${1:-}" in
    "") ;;
    --dev-http) pack_args+=(--cargo-arg=--features=dev-http) ;;
    *) echo "Usage: $0 [--dev-http]" >&2; exit 2 ;;
esac

if [ "$(uname)" != Darwin ]; then
    echo "❌ The iOS build needs macOS and Xcode" >&2
    exit 1
fi
rustup target add aarch64-apple-ios aarch64-apple-ios-sim > /dev/null

./scripts/check-boltffi.sh
# A clean folder: files left by an older boltffi layout would compile twice.
rm -rf apps/ios/generated
cargo run --quiet -p shared --bin codegen --features codegen -- -l swift -o apps/ios/generated
# IPHONEOS_DEPLOYMENT_TARGET comes from `[env]` in .cargo/config.toml
(cd crates/shared && boltffi pack apple "${pack_args[@]}")
echo "✅ apps/ios/generated/Shared"
