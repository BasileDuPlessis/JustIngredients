#!/usr/bin/env bash
# The Android libraries: one .so per ABI (arm64-v8a, x86_64) with the Kotlin bindings and
# types, in apps/android/generated/ for the `:core` module (M7). Checks the 16 KB page
# alignment that Google Play requires (ADR 1).
# --dev-http: also accepts an http:// server (scripts/fake-server.py); never for a release.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -z "${ANDROID_NDK_HOME:-}" ] && [ -f scripts/env.sh ]; then
    # shellcheck source=env.sh
    . scripts/env.sh
fi
if [ ! -d "${ANDROID_NDK_HOME:-}" ]; then
    echo "❌ ANDROID_NDK_HOME is not an NDK directory: '${ANDROID_NDK_HOME:-}'" >&2
    exit 1
fi
pack_args=(--release --deny-skipped)
case "${1:-}" in
    "") ;;
    --dev-http) pack_args+=(--cargo-arg=--features=dev-http) ;;
    *) echo "Usage: $0 [--dev-http]" >&2; exit 2 ;;
esac
rustup target add aarch64-linux-android x86_64-linux-android > /dev/null

./scripts/check-boltffi.sh
cargo run --quiet -p shared --bin codegen --features codegen -- \
    -l kotlin -o apps/android/generated
(cd crates/shared && boltffi pack android "${pack_args[@]}")

readelf=$(find "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt" -name llvm-readelf | head -1)
if [ -z "$readelf" ]; then
    echo "❌ llvm-readelf not found in the NDK" >&2
    exit 1
fi
libs=$(find apps/android/generated/jniLibs -name '*.so')
if [ -z "$libs" ]; then
    echo "❌ No .so in apps/android/generated/jniLibs" >&2
    exit 1
fi
status=0
for so in $libs; do
    # Every LOAD segment must be aligned on 16 KB (0x4000) or more
    bad=""
    for align in $("$readelf" -lW "$so" | awk '$1 == "LOAD" { print $NF }'); do
        if (( align < 16384 )); then bad="$bad $align"; fi
    done
    if [ -n "$bad" ]; then
        echo "❌ $so: LOAD segments aligned on $bad, Google Play wants 16 KB" >&2
        status=1
    else
        echo "✅ $so: 16 KB pages, $(du -k "$so" | cut -f1) KB"
    fi
done
exit $status
