# mobile/

Layout and commands: `README.md`.

Dependencies (Crux, BoltFFI, Facet…): fix upstream, without blocking the product. Full process: `docs/adr/0003-contributions-upstream.md`.
- Search the dependency's issues/PRs before reading its source; cap the analysis at ~½ day.
- Minimal local workaround, with a comment linking the issue or PR.
- Forks only via `[patch.crates-io]` on an exact git rev, listed in `docs/patches.md`.
- Never edit generated bindings or types (Swift, Kotlin).
- No issue, PR or comment published upstream without the owner's approval of the exact text.

Model: build loops (boltffi pack, Gradle, xcodebuild, emulator/simulator runs, measures) run on Sonnet — suggest `/model sonnet` before starting them. Opus for design, ADRs, hard bugs (FFI, threading, panics) and the independent review.
