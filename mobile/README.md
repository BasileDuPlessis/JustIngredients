# mobile/

The iOS and Android app: a Rust core (Crux), bridged by BoltFFI to SwiftUI and Jetpack Compose.
Plan: `../specs/tasks/mobile-app.md`. Decisions: `docs/adr/`. Rules for agents: `CLAUDE.md`.

```text
crates/domain    business rules shared with the server (units, conversion, scaling…); pure, wasm32
crates/app       the Crux core: events, effects, models, views; no I/O, builds for wasm32
crates/effects   Rust executors: HTTP (reqwest), cache (rusqlite)            (M6)
crates/shared    BoltFFI bridge, effect router, Swift/Kotlin type generator (codegen)
apps/ios         SwiftUI app                                                 (M8)
apps/android     Compose app                                                 (M7)
scripts/         bindings and library builds
```

A separate Cargo workspace from the server's, with the same toolchain (`../rust-toolchain.toml`).
Versions are exact (`=x.y.z`) in `Cargo.toml`; the boltffi CLI must match the crate.

## Commands

```bash
cargo test --workspace                       # the core, without network
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check -p app --target wasm32-unknown-unknown
./scripts/check-boltffi.sh                   # installed CLI == pinned crate
./scripts/generate-bindings.sh [swift|kotlin|all]
./scripts/build-android.sh                   # jniLibs (arm64-v8a, x86_64), checks 16 KB pages
./scripts/build-ios.sh                       # XCFramework + Swift package (macOS)
```

Everything under `apps/*/generated/` is generated: never edited, never committed.
Android needs JDK 17, the SDK and NDK r27d (`scripts/env.sh` holds the Mac paths).
CI: `../.github/workflows/mobile.yml` (Linux, on `mobile/**` only).
