#!/usr/bin/env bash
# Generates the bindings without building the libraries: BoltFFI (the bridge) then Crux's
# codegen (Event, Effect, ViewModel…). Usage: generate-bindings.sh [swift|kotlin|all]
# Output in apps/*/generated/, git-ignored: never edit nor commit it.
set -euo pipefail
cd "$(dirname "$0")/.."
target="${1:-all}"

./scripts/check-boltffi.sh

types() { # $1: swift|kotlin, $2: output directory (from mobile/)
    cargo run --quiet -p shared --bin codegen --features codegen -- -l "$1" -o "$2"
}

case "$target" in
    swift|kotlin|all) ;;
    *) echo "Usage: $0 [swift|kotlin|all]" >&2; exit 2 ;;
esac

if [ "$target" != kotlin ]; then
    (cd crates/shared && boltffi generate swift)
    types swift apps/ios/generated
fi
if [ "$target" != swift ]; then
    (cd crates/shared && boltffi generate kotlin)
    types kotlin apps/android/generated
fi
echo "✅ Bindings generated ($target)"
