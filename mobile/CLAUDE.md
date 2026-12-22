# mobile/

Layout and commands: `README.md`.

Dependencies (Crux, BoltFFI, Facet…): fix upstream, without blocking the product. Full process: `docs/adr/0003-contributions-upstream.md`.
- Search the dependency's issues/PRs before reading its source; cap the analysis at ~½ day.
- Minimal local workaround, with a comment linking the issue or PR.
- Forks only via `[patch.crates-io]` on an exact git rev, listed in `docs/patches.md`.
- Never edit generated bindings or types (Swift, Kotlin).
- Upgrading one: read its changelog and diff for behaviour changes (statuses, errors, defaults)
  and check each against our code. The status table `each_server_answer_shows_what_it_means`
  (`crates/app/tests/recipe.rs`) gets a row for any new status; a test of a path where nothing
  goes wrong also asserts that no banner is shown (a 304 read as an error passed every test).
- No issue, PR or comment published upstream without the owner's approval of the exact text.

Model: build loops (boltffi pack, Gradle, xcodebuild, emulator/simulator runs, measures) run on Sonnet — suggest `/model sonnet` before starting them. Opus for design, ADRs, hard bugs (FFI, threading, panics) and the independent review.
