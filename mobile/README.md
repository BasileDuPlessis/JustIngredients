# mobile/

The iOS and Android app: a Rust core (Crux), bridged by BoltFFI to SwiftUI and Jetpack Compose.
Plan: `../specs/tasks/mobile-app.md`. Decisions: `docs/adr/`. Rules for agents: `CLAUDE.md`.

```text
crates/app       the Crux core: events, effects, models, views; no I/O, builds for wasm32
crates/effects   Rust executors: HTTP (reqwest), cache (rusqlite), random bytes
crates/shared    effect router, BoltFFI bridge, Swift/Kotlin type generator (codegen)
apps/ios         SwiftUI app: project.yml (XcodeGen), JustIngredients, UI test
apps/android     Compose app: :core (the Rust library, generated) and :app
scripts/         bindings, library builds, design tokens and icon
design/          tokens.json (colours, spacing, text roles)
```

The business rules come from `../domain`, shared with the server (`../server`).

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
./scripts/build-ios.sh [--dev-http]          # XCFramework + Swift packages (macOS)
./scripts/run-ios-sim.sh [server]            # the app on a simulator, debug → staging
./scripts/test-ios-ui.sh                     # UI test against the fake server (simulator)
./scripts/gen-tokens.py [--check]            # design/tokens.json → Swift, Kotlin, Android res
./scripts/gen-icon.py [--check]              # the launcher icon (Android vector, iOS PNG)
(cd apps/android && ./gradlew installDebug)  # the app, debug build → staging
```

Without Telegram (the Mac cannot reach it): `scripts/fake-server.py`, a fake `/v1` over plain
HTTP; its header says how to sign in on the emulator. It needs `build-android.sh --dev-http`
and `./gradlew installDebug -Pserver=http://10.0.2.2:8787`; rebuild without `--dev-http` after.
On iOS, `build-ios.sh --dev-http` then `run-ios-sim.sh http://127.0.0.1:8787` signs in with no
manual step (the fake `/oauth/authorize` redirects to `jidev://callback`, debug builds only).

Everything under `apps/*/generated/` is generated: never edited, never committed.
Android needs JDK 17, the SDK and NDK r27d (`scripts/env.sh` holds the Mac paths).
iOS needs Xcode and XcodeGen (`brew install xcodegen`); `JustIngredients.xcodeproj` is generated.
CI: `../.github/workflows/mobile.yml` (on `mobile/**` only; the iOS job on pushes to main).
