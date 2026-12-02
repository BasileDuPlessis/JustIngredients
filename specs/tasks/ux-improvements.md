# UX Improvements

## Goal
Make every interaction short and predictable: each action ends in a clean "home" state, recipes
are easy to find, and messages read well. Validated by the user on 2026-10-27 from a review of
`specs/` against the code.

## Scope
- In scope: message formatting, navigation (home message, short commands, Telegram menu),
  recipe creation (title, editing), the recipe list, search, outdated specs.
- Out of scope here: Tesseract removal (Phase 5 of
  [llm-extraction-migration.md](llm-extraction-migration.md)), language preference and export
  (listed at the end as later work). Code-quality items stay in
  [improvement-backlog.md](improvement-backlog.md).

## Findings (2026-10-27)
| # | Area | Finding |
|---|---|---|
| 1 | Creation | Default name "Recipe" when there is no caption; the name is asked only after Confirm. |
| 2 | Display | No `parse_mode`: `**bold**` is shown literally (66 lines of code, 6 locale lines; IMP-025). |
| 3 | Display | 21 user messages start with technical prefixes (`[FORMAT]`, `[EXTRACTION_BUSY]`, …). |
| 4 | Creation | Two buttons per ingredient (✏️ and 🗑️), labels cut at 20 characters: 30 buttons for 15 ingredients. |
| 5 | Creation | Editing an ingredient means retyping the whole line; quantity or name alone cannot be changed. |
| 6 | Creation | The Cancel button of the processing message only arrives after processing (one update per chat at a time). |
| 7 | Recipes | Recipes are grouped by name; same-name recipes (all "Recipe") open a second list by date. |
| 8 | Recipes | 5 recipes per page, alphabetical only. |
| 9 | Recipes | The "Statistics" action mixes recipe details with global user statistics. |
| 10 | Recipes | In group chats listed recipes open as "not found" (`chat.id` vs `from.id`, IMP-024). |
| 11 | Search | The search button answers "coming soon"; the database search uses the English text configuration and is never called. |
| 12 | Settings | The language follows the Telegram app; no choice. |
| 13 | Sharing | No export or sharing of a recipe. |
| 14 | Navigation | After an action the chat is left with prompts and intermediate messages; no way back to a nominal state (user request). |
| 15 | Navigation | `/recipes` is long to type; commands are not proposed after actions; no Telegram command menu (user request). |
| 16 | Specs | `telegram-bot.md` describes `/list`, `/search`, `/delete` and a webhook that do not exist; `ocr-*.md` describe the replaced OCR pipeline; `deployment.md` lists a missing `/health/ocr`; `README.md` links a missing file. |
| 17 | Messages | `use-buttons-instruction` and `error-no-mime-type` are missing in both locales: users see "Missing translation". |
| 18 | Navigation | `/start` and `/help` typed during a dialogue are taken as input (`/help` can become a recipe name). |
| 19 | Creation | Typing "confirm"/"ok" in the review saves the recipe as "Recipe" without asking a name; the button asks it. |
| 20 | Messages | Cancelling a rename answers "Recipe deletion cancelled". |
| 21 | Dead paths | ➕ Add ingredient does nothing in the first review, `cancel_empty` has no handler, `workflow_*` buttons run twice in `ReviewIngredients`, `WaitingForRecipeName` is never entered (IMP-007). |
| 22 | Recipes | The 5-minute recipe/ingredient cache is never cleared on writes: a card opened after a rename, edit or delete can be stale (IMP-010). |
| 23 | Ops | `monitoring/prometheus.yml` scrapes without the token (401 since `METRICS_AUTH_TOKEN`); staging has no token. |
| 24 | Ops | The repository secret `GOOGLE_AI_API_KEY` is unused. |

## Decisions
| Topic | Decision (2026-10-27) |
|---|---|
| Findings | Findings 1–16 accepted by the user (12 and 13 stay "later"); 17–24 found while updating the specs (Phase U0) and added. |
| Nominal state | Superseded by "Clean thread" (U5, 2026-10-28). Before: at the end of a transaction the intermediate messages were deleted, the result kept, then the home message posted. |
| Commands | `/liste`, `/cherche`, `/aide`; English aliases `/list`, `/search`, `/help`; `/start` and `/recipes` still accepted. |
| Free text | Any text sent outside a dialogue is a search in the user's recipes. |
| Photo | Kept while its ingredients are reviewed, deleted with the other messages when the review ends (2026-10-27). |
| Review list | Deleted once the review is confirmed (2026-10-27); the saved recipe stays shown as a card (✅ name, ingredients, card buttons) above the home message (2026-10-28). Since U5.3 (2026-10-28) a creation leaves one line "✅ Recette « X » créée" instead of the card. |
| Clean thread | 2026-10-28, replaces "Nominal state" once Phase U5 ships: the chat keeps only a history (recipe cards and one line per action: created, renamed, modified, deleted) and the recipe list as the last message; everything else is deleted when the action ends. No home message: the list takes its place (its header carries the recipe count and the photo hint), `/start` and `/aide` are shown on demand and deleted at the next action. The user's choices: a creation is one line "✅ Recette « X » créée" without the card (the user's correction after testing U5.3 on staging: the card shows only when a recipe is opened); opening a recipe adds its card to the history and moves the list below, one card per recipe; rename and edit update the cards already shown; a delete turns the card into "🗑️ deleted"; a cancelled creation leaves nothing. |
| Recipe names | 2026-10-28, the user's choice: a user's recipes have unique names. A second "Tarte" (saved or renamed) is stored as "Tarte (2)", then "(3)"…; migration 4 numbered the existing duplicates once, in creation order. The list shows names only (no date). |
| Releases | One production deployment per feature, validated by the user in Telegram before the next one. Changed on 2026-10-27 (after v19): features are grouped, one deployment per phase (U1.3–U1.7 together after RU1). |

## Open Questions
_None at the moment._

## Telegram Constraints
- Callback data ≤ 64 bytes (see the `BUTTON_DATA_INVALID` hotfix of 2026-10-27): buttons carry ids.
- A bot can delete its own messages and, in private chats, the user's messages, for 48 hours.
- Commands: lowercase `a-z`, `0-9`, `_`, at most 32 characters; `setMyCommands` sets the menu,
  per language.
- HTML `parse_mode` requires escaping `<`, `>` and `&` in every user or model text.

## Practices
Same as the migration plan: tasks ≤ 1 hour with a validation, `cargo fmt`/`clippy -D warnings`/
tests green before each commit, one review gate per phase by a fresh reviewer, recorded below.
Handlers stay thin: rendering and decisions go into pure, unit-tested functions.

---

## Status

**All phases U0–U9 have been completed and archived.**

For detailed information about each completed phase and task, see:
[archive/ux-improvements-done.md](../archive/ux-improvements-done.md)

Summary of completed phases:
- Phase U0: Specs That Match the Code (2 tasks)
- Phase U1: Display and Navigation Foundations (7 tasks)
- Phase U2: Recipe Creation (5 tasks)
- Phase U3: My Recipes (4 tasks)
- Phase U5: Clean Thread (5 tasks)
- Phase U6: One Active Message at the Bottom (3 tasks)
- Phase U4: Search (2 tasks)
- Phase U7: OCR Cleanup
- Phase U8: Unit Views (5 tasks)
- Phase U9: Linked Recipes (5 tasks)

All review gates (RU0–RU9) completed with detailed findings documented in the Review Log below.

---

## Later (not planned yet)
- Ops, finding 23 dropped: plan O removed `monitoring/prometheus.yml`, and Fly reads the metrics
  on an internal port without a token. Finding 24 done: the unused `GOOGLE_AI_API_KEY` repository
  secret was deleted by the user on 2026-10-27, with the repository-level `FLY_API_TOKEN`
  (replaced by one deploy token per environment).
- Language preference (`/langue`) instead of the Telegram app language (finding 12).
- Export/share a recipe as text (finding 13); several photos at once.
- Adding several ingredients at once by pasting several lines (refused today: `edit-one-line`).
- Linking and unlinking recipes by hand ("🔗 Lier" on a card), left for later in the linked
  recipes design (2026-11-02).
- Observability on Fly's free managed metrics (user request of 2026-11-02): done as plan O,
  [observability.md](observability.md), in production with v29.

---

## Review Log
| Gate | Date | Commits | Findings | Outcome |
|---|---|---|---|---|
| RU0 | 2026-10-27 | specs at `fd59224` (done late, after U1 and migration Phase 5) | All commands, states, callback prefixes and message keys of the specs exist in `src/bot/`; all 33 relative links resolve. 18 wrong or missing claims: deployment (observability variables never read, deleted repository token, rate limit per TCP peer, CI trigger, `--ha=false`), database design (newest-first query, unused functions, compile-time checks, startup schema check, delete not transactional, two metrics, `update_recipe_ingredients` owner id), bot (typed cancel, `add_more` without handler, query not answered on handler error, `html.rs`), extraction (100-byte names, empty answers not cached), README (variables). | Pass with fixes: all fixed in the specs; code issues to IMP-051 and IMP-052, dead buttons to U2.5. |
| RU1 | 2026-10-27 | `80a6941`, `503f4c9`, `04b6430`, `e1515ba`, `f3ac39a` (U1.3–U1.7) | 1 bug: a delete confirmed or cancelled during another action (rename, quantity question) sent the home message and deleted that action's prompts while it kept running. 4 nits: a command during an action also deleted the previous home message; saved-recipe editing ended without a home message when the recipe was gone; cancelling a delete also removed the card; a new `expect` outside tests. | Pass with fixes, all fixed in the RU1 fix commit. U1.1 part 2 (HTML) is not covered: still open. |
| RU2 | 2026-10-28 | `497f154..877bb8a`: all of U2 and the backlog fixes going into the release (two independent reviewers: bot flows; database, startup, HTTP, extraction guard) | Flows, 4 bugs: an emptied review could be saved with no ingredient (➕ hidden on an empty list); a quantity typed with its unit ("250 g") was refused with a line-format message; list buttons said "expired" while an ingredient was being added to a saved recipe; buttons of an older review acted on the current one (IMP-007 left). Risks and nits: `/annuler` left the review list and the name prompt; the cancel notice vanished after a failed save; groups got a reply to every message when the bot saw them all; typed cancel did not cancel a saved-recipe edit; outdated `review-no-ingredients-help`; missing `edit-invalid-input`. Server side, 1 bug: ingredients saved in one transaction share `created_at` and had no tiebreaker, so edited lines could move. 3 risks: readiness answered OK before the heartbeat existed and stayed 503 up to a minute after the startup `getMe` succeeded; `/health/live` counted against the rate limit. Nits: ingredient names in DB error contexts; quota used by calls refused before the service. Checked clean: HTML escaping, locale keys, callback data length, 4096 limit, panics, migration 2 on a v1 copy and its rollback, transactions and owner checks, `/metrics` auth, `.instrument` conversions, Fluent output. | Pass with fixes, all fixed in the RU2 fix commits. Left: Prometheus scraping gets 401 until it sends the token (finding 23); the migration splitter ignores `$$` and block comments (IMP-028). |
| RU3 | 2026-10-28 | `267a13c` (U3.1–U3.3) | No bug. 1 risk: two recipes with the same name saved the same day had identical buttons (the day-only date). Nits: a page over 1,250 failed the query's offset limit before the past-the-end clamp; 5 dead locale keys; no test of the card keyboard; a test bound compared characters with bytes. Checked clean: owner checks, paging (page count, last page, empty list, stable order), entry points, callback data length, multi-byte truncation, retired-button prefixes, removed keys and functions. | Pass with fixes: same-day duplicates show the time, the page is clamped, dead keys removed, card keyboard test added. |
| RU4 | 2026-10-29 | `57309de` (U4.1, U4.2) | 3 bugs: words matched inside other words ("œufs" found "Bœuf bourguignon" and ranked it first, "poires" "poireaux", "eau" "gâteau", "ail" "volaille"); cutting the final s or x on the query made it worse ("pois" found "poivre", "noix" "noir", "frais" "fraises", "maïs" "maison", "anis" "vanille"); "the" was a small word, so "thé" found nothing. Risks: the 🔍 of an older home message deleted a running review's messages while the review kept waiting, and left that message's buttons; a recipe pasted as text was searched, then deleted with the answer, without the photo tip; a database error answered nothing; English plurals in -oes/-ies missed ("tomatoes", "cherries"); "recette de crêpes" found nothing. Nits: decomposed accents (e + U+0300) not folded; single letters matched almost everything; the list header offered search with no recipe; `/cherche` missing from the menu; specs still said "coming soon" and listed `search_recipes`. Checked clean: owner scoping, escaping of the query, result buttons and callback data, recording as a list, opening a result, `/cherche` without words. | Pass with fixes: whole words with plurals cut on both sides (a word of 6 letters or more also finds the words it starts), "the" kept, "recette"/"recipe" and single letters ignored, combining accents dropped; the 🔍 leaves a running action alone and removes the older home message; several lines or over 80 characters get `free-text-tip` and stay; nothing found adds the photo tip; a database error gets `search-failed`; hint only with recipes; `/cherche` and `/search` in the menu; specs updated. |
| RU7 | 2026-10-29 | `adc2465`, `b38b30b` (typed-line parser, OCR cleanup IMP-048) | 1 bug: a line starting with "−" (U+2212) sliced inside the character and panicked, which can stop the dispatcher and lose every dialogue. 3 regressions: ranges ("2 à 3 tomates", "100-150 g de farine") were saved with the rest as the name; names ending in 0 ("farine type 00") were refused as a quantity; count units without "de"/"of" ("1 can tomatoes", "2 gousses ail") were no longer units. Nits: "1/0" accepted and stored as no quantity; Unicode digits; numbered and glued bullets, the fraction slash and a pasted list (merged into one name); missing French count units; quantity answers refused "20 cl", "2 gousses", "½"; stale docs and comments. Checked clean: removed items no longer referenced, the runtime image without `config/`, units now stored like the extraction, length limits, deleted tests covered only OCR code. | Pass with fixes: no byte slicing on the sign; a range keeps its lower bound flagged ⚠️ (like the extraction), "1-1/2" is 1 1/2; a trailing 0 stays in the name; count units are units except "bouquet" and "filet" (before "de" only); unreadable quantities refused; ASCII digits only; bullets "1)", "•200", "—" and "⁄" handled; several lines get `edit-one-line`; quantity answers share the line's units; one million fuzzed lines without a panic. Left: "1 000 g" (thousands separator) and "x3" read badly. |
| RU8 | 2026-10-29 | `1965238`, `cbc3f91` (U8.1–U8.5) | 3 bugs: the default French view re-rounded saved grams (113 g → 115 g, 0,5 g safran → 1 g, with the "rounded" line); the US view converted oz and lb ("8 oz cream cheese" → "1 cup") and showed quarts, against the design. Lookup: "pâte feuilletée" read as pasta, "corn flakes" as corn (305 g for 2 cups instead of about 55 g), "noix de Saint-Jacques" and "noix de beurre" as walnuts, "levure de bière" as beer, "ice cream" as cream; a metric volume of a solid shown in g ("20 cl crème fraîche" → "200 g"). Risks: one unwritable ingredient made the unit cleanup fail and stopped the startup in a loop; an unstable spelling ("T,") or a NaN quantity changed at every startup; a double tap on the chooser sent the card twice, a failed edit left its buttons live; `/unites` typed twice lost the card. Nits: 995 ml shown as "100 cl", "⅛ tsp" for 5 mg, "0 c. à c.", decimal points for French users in the US view, "1200 g", the startup order in the database spec. Checked clean: the code table equals the spec's, no panic for NaN, infinities, 0 or huge values, migration 5 and its rollback, callback data length and owner checks, `/unites` during an action, the chooser as the only message with buttons, the example recipes. | Pass with fixes: saved metric values exact and never rounded, only computed values rounded; oz and lb kept and no quarts in the US view; metric volumes stay volumes; names that are something else are never converted (129 ingredients, with cereals, popcorn, cane syrup, cream of tartar); the cleanup writes row by row, skips what is unsafe (`units::renormalized`) and never stops the startup; the chooser acts once, removes its buttons if its edit fails and remembers its recipe; the nits fixed. |
| RU9 | 2026-11-02 | `33edf7a`, `2f4788d`, `da879a3`, `77a70e9` (alphabetical list, U9.1–U9.5) | 2 bugs: linked recipes with a long title got identical buttons in the list and the search (the name cut at 30 characters dropped "(section)", and the parts share their creation time), and on the card's 🔗 buttons from 35 characters; "Pour la sauce", "Pour la sauce :" and "POUR LA SAUCE" made three parts ("(sauce)", "(sauce) (2)", "(sauce) (3)"). Risks: lines under no heading after the sections became the main recipe; ➕ joined the part of the raw last line, not the last part shown, and the review numbers jumped; the prompt no longer said headings are not entries, and "Pour servir" / "Pour décorer" became sections; the cards of a linked recipe kept the old name after a rename or a delete of the other. Nits: "Pour la" → "la", "BBQ sauce" → "bBQ sauce", a heading ":" gave "()"; the merge kept parts on screen if its edit failed; the typed-text help listed lines without parts; `linked_recipes` checked the owner of the linked side only; a card could pass 4096 characters with long linked names; the specs said "headings" where the code counts parts. Checked clean: migration 6 and its rollback, an older binary on the new schema, the save in one transaction (a failed part writes nothing, names unique across parts, ingredients in order, every pair linked), `linked_recipes` both ways and per owner, the delete cascade, sections kept through every review path and never on saved recipes, the 🔗 button from the active card only, `compare_names` a total order, the alphabetical pagination. | Pass with fixes: names shortened keeping "(section)" whole (`recipe_parts::short_name`); headings grouped by cleaned title; unheaded lines after a heading join the part above; the review arranged in part order at reading; the prompt says headings are not entries, with more generic headings; linked cards refreshed after a rename or a delete; the title edge cases; the help shows parts; the source owner checked; the linked line capped. "🧩 Une seule recette" removed after the user's test. |
| RU5 | 2026-10-28 | `298df11..c039a48` (U5.1–U5.5, list labels) | 3 bugs: the 📚 button of older home messages ended nothing but deleted a running action's messages (an invisible review or rename kept waiting); an unsupported message re-sent the list in English; the creation card was recorded as a card, so opening or renaming the recipe erased the "créée" history (already replaced by a plain line after the user's test). 2 risks: home messages and lists of earlier versions were never recorded, so they stayed above the new list; a list over 48 hours kept its full header. Nits: answers never recorded (document errors, recipe gone on rename or edit, saved-edit errors, delete errors during an action, a card asked for a gone recipe), `button-expired` pointing to the home message, an orphan record when a delete found the recipe gone. Checked clean: migration 3 from version 2 and its rollback, chat scoping, records after sends, one update per chat at a time, commands during an action, photo failure during a review, saved-recipe edit and cancel, restart. | Pass with fixes: the 📚 button moves the list down without ending a running action; the language is kept; a pressed home or list of an older version is deleted (paged lists are adopted); an old list shrinks to "📚 ⬇️"; the listed answers are transient and the list moves below them; `button-expired` points to the list; the record goes with the card. Left: an album's second failed photo removes the first one's error at once. |
| RU6 | 2026-10-29 | `ae710d2..9c144c0` (U6.1–U6.3, unique names) | 4 bugs: messages over 48 hours kept live buttons (an old "🗑️ Oui, supprimer" could delete weeks later); a photo did not clear earlier answers or a pending delete confirmation (two messages with buttons); ❌ of a delete confirmation during a running review deleted the review but left it active; each answer kept its 📚 when the next one came. 4 risks: after a restart a stale bottom message lost its only button; production cards (never recorded) kept their buttons when an action started from them; migration 4 could leave duplicates ("Tarte", "Tarte", "Tarte (2)") and cut names badly; every consultation made renames slower. Nits: rename to the same name gave a line; an old ✅/❌ during an add to a saved recipe does nothing (pre-existing). Checked clean: the validated flows, stale handling of the new buttons, retired buttons, refresh without buttons in the history, migrations 3 and 4 in their own transactions. | Pass with fixes: old messages lose their buttons; a photo and any answer clear what had buttons (an answer during an action gets none); the delete cancel leaves a running action alone; a stale bottom message keeps 📚; production cards are adopted when an action starts; the numbering moved to a startup pass in Rust (migration 4 is a placeholder); refresh capped at 20 cards; no line for a rename to the same name. Left: the add-to-saved-recipe buttons (pre-existing). |
