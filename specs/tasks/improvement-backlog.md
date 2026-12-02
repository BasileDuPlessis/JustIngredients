# Improvement Backlog

## Goal
Keep one prioritized list of verified code-quality, correctness and security improvements, so
they can be pulled into 1-hour micro-tasks without another review.

## Source and Scope
- Source: Rust best-practices review of 2026-10-26 (read-only). All items were checked in the
  code at commit `6537576`. `cargo clippy --all-targets -W clippy::pedantic -W clippy::nursery`
  and `cargo audit` were run. The test suite was not run.
- In scope: `src/main.rs`, `src/lib.rs`, `src/bot/**`, `src/db.rs`, `src/cache.rs`,
  `src/text_processing.rs` (manual-input parts), `src/validation.rs`, `src/ingredient_editing.rs`,
  `src/deduplication.rs`, `src/dialogue.rs`, `src/localization.rs`, `src/config.rs`,
  `src/errors.rs`, `src/circuit_breaker.rs`, `src/observability*`, `tests/`, `Cargo.toml`.
- Out of scope: code that the LLM migration deletes (`src/ocr*`, `src/preprocessing/`,
  `src/error_correction.rs`, `src/instance_manager.rs`, `src/path_validation.rs`, the hOCR recovery in
  `src/bot/image_processing.rs`).
- Checked and found OK: no SQL injection (all user input goes through `.bind()`; only the static
  migration SQL runs as dynamic SQL). No `std::sync::Mutex` guard is held across an `.await`.

## How to Use
1. Pick the highest-priority open item. Turn it into one or more micro-tasks (<= 1 hour each) in
   the task spec that touches the same code, or work on it directly if it is S effort.
2. Use the IMP id in the commit message (e.g. `fix(bot): IMP-031 ...`).
3. Tick `- [x] Done` here once its Validation steps pass.
4. Items marked **Related: LLM migration** must be done in coordination with
   [llm-extraction-migration.md](llm-extraction-migration.md). Do not do them twice.

## Legend
- Priority: **P0** bug or security issue, fix now. **P1** should fix soon. **P2** quality.
  **P3** nice to have.
- Effort: **S** < 1 h. **M** 1-4 h. **L** > 4 h.

## Summary
| ID | Title | Priority | Effort | Area | Status |
|---|---|---|---|---|---|
| IMP-001 | Every message except `/recipes` is dropped as a duplicate | P0 | S | Bot routing | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-002 | Users can read, rename, edit and delete other users' recipes (IDOR) | P0 | M | Security / DB | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-003 | Bot token can leak into logs; file download has no timeout | P0 | S | Security / HTTP | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-004 | Quantities > 1000 become `0`; confirm button saves `0`; manual "1500 g" rejected | P1 | M | Parsing / Bot | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-005 | Quantity parsing is inconsistent; mixed numbers are saved as NULL | P1 | M | Parsing / DB | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-006 | Multi-row writes are not transactional | P1 | M | DB | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-007 | Buttons that do nothing, and stale buttons that act on the wrong recipe | P1 | M | Bot callbacks | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-008 | Commands are swallowed inside dialogue states; no `/cancel` | P1 | S | Dialogue | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-009 | Telegram limits not enforced (`callback_data` 64 bytes, message 4096 chars) | P1 | M | Bot UI | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-010 | Cache is never invalidated or purged; stale recipes shown after edits | P1 | S | Cache | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-011 | Metrics and health server is publicly reachable; weak auth and rate limiting | P1 | S | Security / Ops | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-012 | `cargo audit` reports 18 vulnerabilities; `deny.toml` unused | P1 | S | Dependencies | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-013 | Integration tests never compiled; CI runs `--lib` only; DB tests destructive | P1 | M | Tests / CI | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-014 | `DATABASE_URL` logged at startup (latent); startup logs lost | P1 | S | Security / Logging | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-015 | `mem::forget(NamedTempFile)` leaks one file descriptor per image | P1 | S | Resources | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-016 | `AppConfig` is not the source of truth; many settings ignored | P2 | M | Config | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-017 | Error types are strings; validation errors matched by string | P2 | L | Error handling | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-018 | No-panic policy not enforced (~70 `expect`/`unreachable!` in scope) | P2 | M | Error handling | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-019 | `span.enter()` held across `.await` (9 sites) | P2 | S | Async / Tracing | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-020 | Misleading metrics and OpenTelemetry that exports nothing | P2 | M | Observability | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-021 | Localization re-parses the `.ftl` file on every message | P2 | S | Localization | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-022 | Dialogue state is in memory only; lost on every deploy | P2 | M | Dialogue | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-023 | Small dialogue handler bugs (rename, cancel text, lost state) | P2 | S | Dialogue | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-024 | User identity mixes `chat.id` and `from.id`; group chats share data | P2 | S | Security / Bot | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-025 | `**bold**` and code fences shown literally (no `parse_mode`) | P2 | M | Bot UI | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-026 | Schema: missing index, no cascade, raw text duplicated per ingredient | P2 | S | DB | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-027 | Positional `row.get(i)` (panics) and duplicated row mapping | P2 | M | DB | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-028 | Inline migrations with a hand-written SQL splitter | P2 | M | DB | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-029 | `update_recipe_ingredients` binds `telegram_id` as `user_id` | P2 | S | DB | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-030 | One global circuit breaker without a half-open state | P2 | M | Resilience | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-031 | Tests do not exercise handlers; several tests are tautological | P2 | L | Tests | ⚠️ Partly done (see below) |
| IMP-032 | Logging hygiene: user content at `info`, `error!` on normal paths | P2 | S | Logging | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-033 | Locale placeholder bug: `.replace("{}", …)` vs `{$msg}` | P2 | S | Localization | ✅ Obsolete → [archive](../archive/improvement-backlog-done.md) |
| IMP-034 | Dependency hygiene: unused crates, duplicates, two TLS stacks, no MSRV | P3 | M | Dependencies | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-035 | Dead code (unused caches, DB functions, handlers, helpers) | P3 | M | Code organization | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-036 | Oversized modules and duplicated handlers | P3 | L | Code organization | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-037 | `docs/schema.sql` does not match the live migration | P3 | S | Docs | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-038 | `u64 as i64` casts for Telegram ids; curated clippy pedantic set | P3 | S | Lints | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-039 | Health checks load Tesseract every minute; bot-token check is a no-op | P3 | S | Observability | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-040 | Pre-push hook untracked, slow, and missing `cargo fmt --check` | P2 | S | Tooling | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-041 | Docker image built twice, pushed on PRs, no build cache, unused CI artifact | P2 | M | CI/CD | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-042 | Deprecated Node 20 actions; smoke tests on Node 18 check health only | P3 | S | CI/CD | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-043 | README describes a pipeline that does not exist | P3 | S | Docs | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-044 | Dispatcher panics when Telegram is unreachable or the token is invalid at startup | P2 | S | Reliability | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-045 | Locale keys used in code are not checked against the `.ftl` files | P2 | S | Localization | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-046 | Timing benchmarks run as blocking tests | P2 | M | Tests / CI | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-047 | No per-user limit on paid extractions | P3 | S | Cost | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-048 | OCR leftovers kept only for tests | P3 | S | Observability | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-049 | About 40 locale keys are never used by the code | P3 | S | Localization | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-050 | Deploys use the image tag, not its digest | P3 | S | CI/CD | ✅ Done → [archive](../archive/improvement-backlog-done.md) |
| IMP-051 | Observability and HTTP settings of `.env.example` are never read | P3 | S | Config | ✅ Closed (dup of IMP-016) → [archive](../archive/improvement-backlog-done.md) |
| IMP-052 | `update_recipe_ingredients` writes the Telegram id as `ingredients.user_id` | P3 | S | Database | ✅ Done → [archive](../archive/improvement-backlog-done.md) |

## Verification of Earlier Findings
| # | Earlier finding | Result | Item |
|---|---|---|---|
| 1 | `DATABASE_URL` logged in plaintext | Confirmed with a correction: the line exists (`src/main.rs:198`), but the tracing subscriber is installed later (`src/main.rs:230`), so today the event is discarded. It becomes a real leak as soon as tracing init moves earlier. | IMP-014 |
| 2 | Token in download URL can reach logs; no timeout | Confirmed | IMP-003 |
| 3 | `mem::forget(NamedTempFile)` leaks a file descriptor | Confirmed | IMP-015 |
| 4 | Quantity > 1000 set to `0`; confirm button ignores the flag | Confirmed, and it also makes manual input of "1500 g" fail | IMP-004 |
| 5 | `db.rs:680` binds `telegram_id` as `user_id` | Confirmed, but the function is only called from tests | IMP-029 |
| 6 | `.replace("{}", msg)` never matches `{$msg}` | Confirmed | IMP-033 |
| 7 | Edit paths use `.parse::<f64>()` | Confirmed. The main save path also loses mixed numbers (`1 1/2`) | IMP-005 |
| 8 | `ObservabilityConfig::default()`; `AppConfig.ocr` unused at runtime | Confirmed, and the DB pool and HTTP timeout settings are ignored too | IMP-016 |
| 9 | `docs/schema.sql` stale | Confirmed | IMP-037 |
| 10 | Global circuit breaker without half-open state | Confirmed | IMP-030 |
| 11 | `tests/integration/*.rs` never compiled; CI `--lib` only | Confirmed | IMP-013 |
| 12 | Migrations inline in `db.rs` | Confirmed | IMP-028 |

---

## Open Items

### IMP-031: Tests do not exercise handlers; several tests are tautological
- [ ] Done
- Status: Partly done (2026-11-04): `tests/handler_tests.rs` sends updates through the real
  tree (`bot::dispatch::handler_tree`, moved out of `main.rs`) with `teloxide_tests` (a fake
  Telegram server, dev-dependency; its h2 0.3 advisory ignored in `deny.toml`, dev-only), a
  fake extractor and a `#[sqlx::test]` database, in CI. The cleanup's pool is replaceable
  (`RwLock`) so that each test uses its own database. Tests: `/start`; the user report of
  2026-11-03 (a ⚠️ line's menu, then a typed quantity: that line is fixed, the list comes down
  with its buttons; checked to fail with the fix removed); a text not understood. The photo
  itself cannot go through: the fake server's files are always "Hello, world!", not an image,
  so the review starts from its stored state. Also (2026-11-04): ✅ with the caption's name
  saves; ✅ without a name asks it, the typed name saves; ❌ saves nothing; an older list's ✅
  cannot save (fails with the stale check removed); a saved recipe's edit (menu, typed
  quantity, ✅) writes the quantity; rename; delete after its confirmation; a review in parts
  saves "Malva pudding" and "Malva pudding (sauce)", linked; `/unites` then a view stores it;
  `/cherche` finds only the recipe with the word; the ninth recipe is on the next page.
  14 scenarios. Left: the photo itself (the fake server's files are not images).
- Priority: P2. Effort: L. Area: Tests.
- Location: `tests/bot_tests.rs:399-470` (calls `Vec::remove` itself instead of the handler),
  `tests/bot_tests.rs:1002-1030` (checks button text, not `callback_data` length), no test references
  `message_handler_with_cache` or `callback_handler_with_cache`.
- Problem: the suite builds structs and keyboards but never sends an update through the dispatcher,
  which is why IMP-001, IMP-004, IMP-007 and IMP-023 went unnoticed.
- Proposed fix: add a seam: handlers depend on a small `trait Messenger` (send, edit, answer) and on a
  repository trait, or use the `teloxide_tests` crate. Write scenario tests: photo → review → confirm
  → saved, edit, delete, cancel, stale button, forged callback (IMP-002).
- Validation: at least one test per `RecipeDialogueState` variant goes through the real routing
  function, and these tests run in CI (IMP-013).

---

## Triage of 2026-10-28
Read-only check of every open item against `main` at `1c10336`, after UX phase U1, part of U2 and
migration Phase 5. Ticked above: 004, 005, 006, 009, 012, 029, 030, 033, 039, 040, 041, 051, 052.
- Scheduled in the UX plan: 007 (U2.5; the message-id check and answering the query after a
  failing handler are not planned yet), 010 (U3.4), 024 (U3.3), the search part of 026 (U4.1).
- Partly done: 008 (no French cancel word nor `/annuler`), 011 (public health server, staging
  without metrics token, limiter per proxy peer), 013 (`tests/integration/bot_flow_tests.rs`
  never compiled), 016 (observability and HTTP settings ignored), 023 (a failed save loses the
  review), 025 (English, UTC dates on cards), 034, 042.
- Still open as described: 017–022, 026–028, 031, 032, 035–038, 044, 047–050.

## Triage of 2026-11-02
Read-only check of the 17 open items against `main` at `2bd3e01` (after UX phases U5–U9 and plan
O). Counts from `rg`, and from `cargo clippy --lib --bins` with the panic lints for IMP-018.
- Looks done, to close after a handler check: 023 (✅ and a typed confirm word share
  `confirm_review`, which keeps the caption; the `ref mut` copy of the state is gone).
- Partly done since 2026-10-28:
  - 016: OpenTelemetry settings are gone and the pool reads `max_connections` and the connect
    timeout. Left: the second validation in `main.rs` (`validate_environment_variables`,
    `validate_http_client_config`), the dedup TTL (300 s) and the bot HTTP timeout (30 s)
    hard-coded, their variables never read.
  - 018: 40 `expect` and 1 `unreachable!` outside tests (about 70 before): 22 in
    `editing_callbacks.rs`, 9 in `review_callbacks.rs`, 5 in `db.rs`. CI still passes
    `--allow clippy::expect_used`.
  - 034: `tokio-util` removed, `thiserror` 2, toolchain and Docker images pinned. Left:
    `lazy_static` (one use), `native-tls` still compiled through reqwest's default features, no
    `rust-version`, 53 crates in two versions or more.
  - 035: `OcrResultCache` removed. Left: `DbQueryCache` (`CacheManager.db_cache`) is never used
    outside `cache.rs`; the untracked `editing_callbacks.rs.bak` is the user's.
  - 042: actions on current versions, Node 22 for the smoke tests. Left: the smoke tests check
    health only (no `getMe`, no extraction).
  - 049: 28 of 190 keys are named nowhere in `src/` or `tests/`, 13 more only in tests.
- Unchanged: 017 (23 `AppError::Validation("…")`, the "message is not modified" text match), 022
  (`InMemStorage`: a review in progress, a paid Gemini read, is lost at each deploy), 024 (the
  `owner_id` newtype only, no leak), 026 (the FK from `recipes.telegram_id` to `users` only; the
  search part was done by U4.1), 027 (64 `row.get`, no `query_as!`), 028 (the splitter, no
  `sqlx::migrate!`), 031 (no test goes through a handler), 036 (`db.rs` 2,330 lines,
  `dialogue_manager.rs` 1,278), 038 (49 `.0 as i64`), 050 (staging deploys the tag; production
  records the digest only for its rollback).
