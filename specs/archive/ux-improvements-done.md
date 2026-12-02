# UX Improvements — Completed Phases

This file contains all completed phases from the UX improvements plan, archived on 2026-12-02.
For the introduction and any remaining work, see `../tasks/ux-improvements.md`.

---

## Phase U0: Specs That Match the Code

### Task U0.1: Rewrite `telegram-bot.md` (<= 1 hour)
- [x] Done
- Description: actual commands, long polling, extraction by `IngredientExtractor`, real dialogue
  states and flows; mark this plan as the source of upcoming changes.
- How to validate: every command, callback prefix and state listed exists in `src/bot/`.

### Task U0.2: Retire the OCR specs and fix the index (<= 1 hour)
- [x] Done
- Description: mark `ocr-processing.md` and `ocr-text-cleaning.md` as superseded (deleted with
  migration Task 5.5), fix `deployment.md` health endpoints, rewrite `specs/README.md` index
  (feature specs, task plans, backlog).
- How to validate: no link in `specs/` points to a missing file.

### Review gate RU0
- [x] Done (2026-10-27, see the Review Log)

## Phase U1: Display and Navigation Foundations

### Task U1.1: HTML formatting with escaping (findings 2) (<= 1 hour per area)
- [x] Done
- Description: one helper to send/edit messages with `parse_mode = HTML`; every interpolated
  user or model text (recipe names, ingredients, captions, transcriptions) escaped; `**x**`
  becomes `<b>x</b>` in code and locales. Done area by area (review, recipes, help/welcome,
  errors) to keep commits small.
- How to validate: unit tests of the escaping helper (`<script>`, `&`, names with `*`); no `**`
  left in `src/bot` or `locales/`.
- Progress (feature 1, 2026-10-27): the literal `**` markers are gone from messages and locales
  (plain text everywhere, guarded by a localization test). Remaining: HTML with escaping for the
  key screens (review list, recipe card, home, help), built so text cannot break the markup;
  enabling HTML globally would break any message whose user text contains `<`, `>` or `&`.
- Done (2026-10-27, part 2): `bot::html` (`Html` built only from escaped text, `<b>`, `<pre>`;
  `send_html`/`edit_html`; `Html` does not convert to `String`). Renderers in `ui_builder`
  (review list, saved-recipe editing view, recipe card, card after editing) and for home, welcome
  and help; the no-ingredients transcription moved from literal ``` to `<pre>`. Escaping and
  renderer unit tests. Manual check pending in Telegram.

### Task U1.2: User messages without technical prefixes (finding 3) (<= 1 hour)
- [x] Done
- Description: drop `[FORMAT]`, `[EXTRACTION_BUSY]`… from the 21 locale messages; the codes stay
  in logs and metrics.
- How to validate: localization test that no message value starts with `[`; existing tests updated.

### Task U1.3: Short commands and the Telegram menu (finding 15) (<= 1 hour)
- [x] Done
- Description: `/liste`, `/cherche`, `/aide`, English aliases `/list`, `/search`, `/help`, `/start` and `/recipes`
  kept for compatibility; `setMyCommands` at startup for `fr` and `en` so the menu button lists them.
- How to validate: command parsing tests; menu visible in the Telegram app after deploy.
- Done (2026-10-27): `bot::commands` parses the commands (case-insensitive, `@botname` ignored)
  and sets the menu (`/liste` `/aide` in French, `/list` `/help` otherwise); welcome and help list
  them. `/cherche` answers "coming soon" and joins the menu in U4.2. Also fixed: three broken
  characters (U+FFFD) in the English welcome and help, now caught by the localization test.

### Task U1.4: Home message (findings 14, 15) (<= 1 hour)
- [x] Done
- Description: one pure renderer for the home message (number of recipes, last recipes as
  buttons, clickable `/commands`, "send a photo" hint) and one function that sends it, called at
  the end of every finished transaction (save, cancel, delete, rename, edit of a saved recipe).
- How to validate: renderer unit tests (0, 1, many recipes; both languages); manual check that
  each listed transaction ends with it.
- Done (2026-10-27): `bot::home` (`render_home`, `send_home`) and
  `db::get_user_recipes_newest_first` (reusable for U3.1). It replaces the post-save
  "What next?" buttons. Also fixed: an invalid new name no longer ends the rename dialogue, and
  the caption save confirmation no longer shows ✅ twice. Manual check pending in Telegram.

### Task U1.5: Transaction cleanup (finding 14, hybrid decision) (<= 1 hour)
- [x] Done
- Description: dialogue states record the message ids a transaction creates (bot prompts and
  user replies); at the end they are deleted, ignoring messages older than 48 h, then the home
  message is posted.
- Done (2026-10-27): `bot::cleanup` records message ids per chat, outside the dialogue states
  (they are rebuilt at every transition): the user's texts in a dialogue and the prompts sent
  with `send_transient`. `send_home` deletes them and the previous home message. The photo is
  kept during the review and deleted when it ends (user decision, 2026-10-27). Kept: ingredient
  list, saved or cancelled notice, recipe card. Manual check pending in Telegram.
- Note: the quantity question prompt id is still never stored in the dialogue state
  (`handle_quantity_correction_input` edits a copy returned by `dialogue.get()`); cleanup does not
  need it any more, the field can go with U2.5.
- How to validate: unit test of the id bookkeeping; manual run of a full creation: only the
  saved recipe (if kept) and the home message remain.

### Task U1.6: Commands always win (finding 18) (<= 1 hour)
- [x] Done
- Description: a message starting with `/` is a command in every dialogue state: it ends the current
  transaction (with the U1.5 cleanup) and runs; it is never taken as a name, quantity or ingredient.
- How to validate: dialogue tests: `/aide` while naming a recipe shows the help and no recipe is saved.
- Done (2026-10-27): `commands::route_text` (pure, tested) sends every `/` text to the commands,
  in every state; a running action is exited and its recorded messages deleted first. `/liste`
  no longer bypasses the dialogue. Unknown commands answer `unknown-command` with the menu.
  Known limit: the interrupted review or edit message keeps its (now inactive) buttons.

### Task U1.7: Small message fixes (findings 17, 20) (<= 1 hour)
- [x] Done
- Description: add the missing `use-buttons-instruction` and `error-no-mime-type` messages; the
  rename cancellation says "rename cancelled"; a test checks that every key used in code exists in
  both locales (IMP-045).
- How to validate: the locale-key test fails when a key is missing.
- Done (2026-10-27): `use-buttons-instruction`, `error-no-mime-type` and `rename-cancelled` added
  in both locales; the new key test failed on the first two before they were added.

### Review gate RU1
- [x] Done (2026-10-27, see the Review Log)

## Phase U2: Recipe Creation

### Task U2.1: Recipe title read by Gemini (finding 1) (<= 1 hour)
- [x] Done
- Description: nullable `title` in the extraction schema and prompt; precedence caption (without
  links) > title > ask; benchmark and live test rerun.
- How to validate: schema/prompt tests; live test returns a title for a titled page; saved name.
- Done (2026-10-27): `title` (string or null, required) in the schema and `Extraction`; the prompt
  asks for the printed title and forbids inventing one; `known_recipe_name` (caption > title >
  ask, unit-tested). The live test now checks the title (null on the only fixture, which has
  none); it could not run locally (the `.env` key is the revoked one): check on staging with a
  titled and an untitled page. The benchmark was not rerun (it only scores ingredients).

### Task U2.2: One button per ingredient (finding 4) (<= 1 hour)
- [x] Done
- Description: the review keyboard shows one button per ingredient (full label, Telegram limit
  instead of 20 characters) that opens a small menu: change quantity, change name, delete, back.
- How to validate: keyboard tests (15 ingredients → 15 + action buttons, callback data ≤ 64 bytes).
- Done (2026-10-27): one `item_<i>` button per ingredient (full line, cut beyond 60 characters)
  opens a menu in the same message (quantity, name, whole line, delete, back), for both the review
  and saved-recipe editing; `parse_ingredient_action` and keyboard tests (15 ingredients → 15 + 2
  rows, callback data ≤ 64 bytes).

### Task U2.3: Field-level editing (finding 5) (<= 1 hour)
- [x] Done
- Description: "change quantity" asks only the quantity (`parse_quantity_answer`, `-` for none);
  "change name" asks only the name; retyping the whole line still works.
- How to validate: dialogue tests for both paths and the flag cleared.
- Done (2026-10-27): `IngredientField` (`Line`, `Quantity`, `Name`) in both editing states;
  `ingredient_editing::apply_edit`, `with_quantity` (clears the ⚠️ flag) and `with_name`, unit
  tested. Also fixed: saved ingredients without quantity were turned into "1" when editing a saved
  recipe.

### Task U2.4: Honest processing message (finding 6) (<= 1 hour)
- [x] Done (2026-10-28): the processing message is "⏳ Lecture de la recette…" without a button.
  Running the extraction outside the chat's update was not cheap (dialogue updates racing a new
  photo), so the Cancel button was removed: a press was only handled after the extraction and
  then cancelled the review that had just appeared. An old `cancel_processing` button answers
  "no longer active" and loses its keyboard.
- Description: remove the Cancel button that cannot act during processing (or run extraction
  outside the per-chat update so it can, if cheap); show "⏳ Reading the recipe…".
- How to validate: no dead button; message replaced by the review or an error.

### Task U2.5: One confirm behaviour, no dead buttons (findings 19, 21) (<= 1 hour)
- [x] Done (2026-10-28): ✅ and a typed confirm word call one `confirm_review` (name asked when
  there is no caption or title; flagged quantities sent back to the ⚠️ lines), ❌ and a typed
  cancel word call one `cancel_review` (the list loses its buttons); ➕ works in the first review
  (same focused prompt as an edit); the emptied list offers ➕ and a working ❌ (first review and
  saved recipe); `cancel_empty`, the duplicate `workflow_*` dispatch, `AwaitingQuantityCorrection`
  and `WaitingForRecipeName` are gone. `noop` stays inert on purpose. Not covered by a handler
  test (no fake Telegram, IMP-031): both paths call the same function. Left: a command typed
  during a review leaves the list, whose buttons then answer "no longer active".
- Description: typed "confirm" behaves like the button (asks the name when there is no caption or
  title); ➕ Add ingredient works in the first review; remove `cancel_empty`, the duplicate
  `workflow_*` dispatch and the unused `WaitingForRecipeName` state.
- How to validate: dialogue tests for typed and button confirm; grep shows no unhandled callback.
- Found by RU0 (2026-10-27): typed "cancel"/"stop" in a review leaves the list with inactive
  buttons; `add_more` is offered after deleting the last line of a saved recipe but has no handler
  there; `noop` has no handler (harmless, the query is answered).

### Review gate RU2
- [x] Done (2026-10-28, see the Review Log)

## Phase U3: My Recipes

### Task U3.1: One entry per recipe, newest first (findings 7, 8) (<= 1 hour)
- [x] Done (2026-10-28): `bot/recipe_list.rs`, used by `/liste`, the home's 📚 button and the page
  buttons; 8 per page, `recipe_instance:<id>`. Labels: the name alone (the date was dropped at
  the user's request, 2026-10-28: hard to read), with the day, and the time if needed, only for
  names that appear twice on the page. The name-grouped list, its
  fingerprints (`recipe_selection.rs`) and the same-name screen are gone; their old buttons are
  retired (stale). Removed with them: the unused legacy `callback_handler`,
  `get_user_recipes_paginated`, `get_user_recipe_names`, `get_recipes_by_name`. Tested: the
  existing `get_user_recipes_newest_first` DB test (owner, order, paging, same names) and keyboard
  unit tests.
- Description: list recipes by id (no grouping by name), newest first, 8 per page, label
  "name · date"; buttons carry the recipe id; the same-name "instances" screen disappears.
- How to validate: DB test of the query (owner-scoped, order, paging); keyboard tests.

### Task U3.2: Recipe card (finding 9) (<= 1 hour)
- [x] Done (2026-10-28): the card keeps rename, edit ingredients, delete and back; Statistics is
  gone with `handle_recipe_statistics`, `get_user_recipe_statistics` and 11 locale keys, and the
  📊 buttons of older cards are retired (stale).
- Description: the card shows the ingredients and the actions rename, edit ingredients, delete,
  back; "Statistics" is removed (a `/stats` command can come later).
- How to validate: card renderer tests.

### Task U3.3: One owner identity (finding 10, IMP-024) (<= 1 hour)
- [x] Done (2026-10-28) by IMP-024: groups are politely refused (`private-chat-only`), so the chat
  id is always the user id; buttons use `from.id`, text paths the chat id, which are equal. No DB
  test with chat id ≠ user id: that case cannot reach the handlers any more.
- Description: use the Telegram user id for listing and saving everywhere (private chats are
  unaffected: chat id = user id); decide whether groups are supported or politely refused.
- How to validate: DB tests with chat id ≠ user id.

### Task U3.4: Fresh recipe data after every change (finding 22, IMP-010) (<= 1 hour)
- [x] Done (2026-10-28, ahead of U3: the recipe reads no longer use a cache, rather than invalidating it
  at every write; queries take a few milliseconds)
- Description: invalidate the cached recipe and ingredient entries on rename, edit, delete and save,
  so the card and the home message never show stale data.
- How to validate: cache tests: read, rename, read again returns the new name.

### Review gate RU3
- [x] Done (2026-10-28, see the Review Log)

## Phase U5: Clean Thread (before U4, user priority of 2026-10-28)
Goal: the chat reads as a history of recipes and actions, with the recipe list always last (see
"Clean thread" in the Decisions). Telegram deletes only messages under 48 hours, but a bot can
edit its own messages at any time: older messages that should go are edited down instead.

### Task U5.1: Message registry in the database (<= 1 hour)
- [x] Done (2026-10-28): migration 3, `db::{record,forget,take}_chat_message(s)`, `bot::cleanup`
  on top of them (pool given once at startup); DB tests for kinds, chats, taking once and the
  48-hour cut-off. Staging restart check pending.
- Description: migration 3, table `chat_messages (chat_id, message_id, kind, recipe_id,
  sent_at)`, kind `list`, `card` or `transient`; `bot::cleanup` records and takes messages there
  instead of in memory, so a deploy or restart no longer forgets the list or an action's
  messages. Only message ids are stored, never their content (user's agreement, 2026-10-28): one
  list, one card per shown recipe and the running action's messages per user.
- How to validate: DB tests (record, take once, per chat, kinds, 48-hour cut-off); after a
  staging restart the next action still deletes the previous list.

### Task U5.2: The recipe list as the last message (<= 1 hour)
- [x] Done (2026-10-28): `home::send_home` deletes the action's messages and the previous list
  (an old list loses its buttons instead), then sends page 1 silently with the header that
  replaced the home message (`recipe_list::render_list_header`); `/liste`, `/annuler` and the
  older 📚 buttons do the same, `/start` keeps its welcome above the list (`move_list_down`).
- Description: `send_home` becomes "move the list down": delete the previous list (or, older
  than 48 hours, edit it to one neutral line without buttons) and send page 1 without
  notification. Its header replaces the home message: the recipe count and the photo hint, an
  onboarding text when there is no recipe. `/liste` does the same; `/start` shows the welcome as a
  transient message, then the list.
- How to validate: renderer tests of the header; manual: every action ends with exactly one list
  at the bottom.

### Task U5.3: One line per action (<= 1 hour)
- [x] Done (2026-10-28): creation line "✅ Recette « X » créée" (first a card with that title, replaced by the line at the user's request); rename, edit (when
  something changed) and delete lines, silent; the deleted recipe's card becomes its line; a
  cancel leaves nothing; end-of-action errors and photos that gave no review stay until the next
  action (`home::send_home_keeping`). Four replaced locale keys removed.
- Description: a creation leaves the saved card titled "✅ Recette « X » créée"; rename, edit and
  delete leave "✏️ « X » renommée en « Y »", "📝 « X » modifiée", "🗑️ « X » supprimée", sent
  without notification; a cancelled creation leaves nothing; errors (not a recipe, daily limit,
  save failed) stay until the next action, then go.
- How to validate: renderer tests of each line in fr and en; manual run of each action.

### Task U5.4: One card per recipe, always current (<= 1 hour)
- [x] Done (2026-10-28): `bot/cards.rs` (`show_card`, `refresh_cards`), cards recorded with
  their recipe (`chat_messages`, `find_recipe_messages`). Opening replaces the earlier card and
  moves the list below; rename and edit update the cards in place; the editing view of a saved
  recipe is now transient (before, it became a second card and the first one kept the old
  ingredients); a delete turns its card into the line and removes the others; ⬅️ forgets the
  card. DB test of the card records; the rest is checked manually on staging.
- Description: cards are recorded with their recipe id. Opening a recipe deletes its previous
  card (or strips its buttons after 48 hours) and sends the card above the list; a rename or an
  edit updates every recorded card of the recipe in place; a delete turns the card into the
  "🗑️ supprimée" line.
- How to validate: DB-backed tests of the card bookkeeping; manual: open, rename, open again,
  delete.

### Task U5.5: Everything else is transient (<= 1 hour)
- [x] Done (2026-10-28): typed commands, `/aide`, `/cherche`, unknown commands, free text and
  unsupported messages with their answers, and an ignored delete confirmation are transient; the
  answers appear above the list (`move_list_down`). Telegram toasts leave nothing anyway.
  `telegram-bot.md` rewritten along U5.2–U5.5.
- Description: `/aide`, `/start`, unknown commands, free text and the bot's answers, delete
  confirmations and "button no longer active" toasts leave nothing once the next action ends;
  the "Nominal state" decision and `telegram-bot.md` are rewritten for the new model.
- How to validate: manual review of a long session on staging: only cards, action lines and one
  list remain.

### Review gate RU5
- [x] Done (2026-10-28, see the Review Log)

## Phase U6: One Active Message at the Bottom (user request of 2026-10-29)
Replaces U5's "list always last" (see `ux-thread-wireframes.md`, validated: A list after a
rename or an edit, B every consultation stays in the history, C history cards are kept
current). The history has no buttons: recipe cards and action lines. The bottom message is the
only one with buttons: the recipe list, or the action in progress whose last button is its
single exit ("❌ Annuler" during an action, "📚 Liste des recettes" otherwise).

### Task U6.1: The card replaces the list, history without buttons (<= 1 hour)
- [x] Done (2026-10-29): kind `active_card`; `cleanup::delete_lists` and `delete_tracked` turn
  it into a history card without buttons; `cards::show_card` no longer removes earlier copies
  nor sends the list below; `show_list` button on the card.
- Description: opening a recipe deletes the list and sends the card with ✏️ 📝 🗑️ and
  "📚 Liste des recettes" (recorded as the active card); that button (and the old ⬅️ and 📚
  buttons) turns the card into history (no buttons) and sends the list; any end of action does
  the same; rename and edit update every card of the recipe in place, the history ones without
  buttons.
- How to validate: open, back to the list, open again: two cards in the history, none with
  buttons, one list.

### Task U6.2: One exit per action (<= 1 hour)
- [x] Done (2026-10-29): rename, edit and delete retire the card (`cleanup::delete_lists`) and
  their message ends with "❌ Annuler" (`cancel_action`, `cancel_review`, `cancel_delete_recipe`),
  which goes back to the card (`home::back_to_card`, `cleanup::reactivate_card`); typed cancel
  words do the same; the name prompt of a creation has "❌ Annuler"; keyboards end with ➕, ✅,
  then ❌ on its own last row; the delete confirmation is "🗑️ Oui, supprimer" / "❌ Annuler".
- Description: rename, edit and delete from the card turn it into history and show their
  message with "❌ Annuler" as the last button, which deletes it and makes the card active
  again; the name prompt of a creation gets "❌ Annuler"; ✅ Valider and ❌ Annuler are no longer
  side by side.
- How to validate: cancel each action; the card comes back with its buttons.

### Task U6.3: Answers at the bottom with the list button (<= 1 hour)
- [x] Done (2026-10-29): `home::answer_at_bottom` and `send_home_keeping` put the
  "📚 Liste des recettes" button on the answer instead of sending the list; `move_list_down`
  removed; a photo ends the running action and clears the bottom.
- Description: `/start`, `/aide`, unknown commands, free text, unsupported messages and photo
  errors replace the list or the active card and carry "📚 Liste des recettes"; a photo during an
  action ends it.
- How to validate: manual session on staging.

### Review gate RU6
- [x] Done (2026-10-29, see the Review Log)

## Phase U4: Search

### Task U4.1: French-aware search (finding 11) (<= 1 hour)
- [x] Done (2026-10-29), approach changed: `db::searchable_recipes` reads names and ingredient
  names in one query and `crate::search` matches in Rust (case, accents, ligatures, plurals,
  small words ignored; names rank above ingredients). No `unaccent` (needs extension rights the
  app user may not have on Fly) and no index: a user has at most a few hundred recipes. Tests:
  unit tests of the matching, a DB test ("creme" finds "Crème brûlée", "farine" by ingredient,
  another user's recipe never appears). The English `search_recipes` was removed.
- Description: search on recipe names and ingredient names with a `simple` text configuration
  plus `unaccent` (French and English recipes), owner-scoped, ranked; index migration.
- How to validate: DB tests: "creme" finds "crème brûlée", "farine" finds recipes by ingredient,
  another user's recipes never appear.

### Task U4.2: Search command, button and free text (finding 11) (<= 1 hour)
- [x] Done (2026-10-29): `/cherche <mots>`, free text outside an action and the 🔍 of older home
  messages; results at the bottom (up to 8 recipe buttons, then 📚 Liste des recettes), recorded
  as a list so opening a result replaces them; the list header says how to search. After RU4:
  whole words, `/cherche` in the menu, a pasted recipe (several lines, over 80 characters) gets
  the photo tip instead of a search.
- Description: `/cherche <mots>` (and `/search`), the search button asks for words, and any text sent
  outside a dialogue is searched; results use the recipe list component of U3.1.
- How to validate: handler-level tests of parsing; manual search in Telegram.

### Review gate RU4
- [x] Done (2026-10-29), see the review log.

## Phase U7: OCR Cleanup (user approval of 2026-10-29)

Done (2026-10-29, in v26): the typed-line parser on `units.rs` replaces the OCR
`MeasurementDetector` (`adc2465`), the OCR leftovers are removed (`b38b30b`, IMP-048), review
RU7 fixes in `cefaae3`. See the review log.

## Phase U8: Unit Views (user request of 2026-10-29)

Validated design, wireframes and conversion table: [measure-conversion.md](measure-conversion.md).
Each user picks how recipe cards show measures (`/unites`, `/units`): as in the recipe, all in
weight (g), French units (g, cl; the default) or US units (cups, oz). Stored recipes never
change, except the one-off cleanup of units saved before normalization.

### Task U8.1: Conversion table (<= 1 hour)
- [x] Done (2026-10-29): `src/conversion.rs`, rows generated from the design's table; a test
  checks that every name of the table finds its own ingredient.
- Description: `src/conversion.rs` with the two constant tables of the design (units in g or
  ml; 129 ingredient densities (after RU8) in g/l with French and English names, liquid or solid) and the
  name lookup (folded whole words like the search, most specific name first, ties by the first
  word in French and the last in English).
- How to validate: unit tests: a cup of flour is 120 g, a tablespoon of butter 14 g; "lait de
  coco" is not milk, "farine de riz" is not flour, "almond milk" is milk; unknown names find
  nothing.

### Task U8.2: The four views (<= 1 hour)
- [x] Done (2026-10-29): `src/unit_view.rs` (`show_measure`); the design's two recipes are its
  tests, in the four views.
- Description: a pure function giving the quantity and unit to show for a saved ingredient in a
  view and language: conversions of the design's defaults table, kitchen rounding, French unit
  labels and decimal comma, US fractions.
- How to validate: unit tests with the two example recipes of the design, in the four views.

### Task U8.3: Cleanup of stored units (<= 1 hour)
- [x] Done (2026-10-29): `db::normalize_saved_units`, run at startup after the numbering; DB test on the production spellings, idempotent.
- Description: a startup pass (like the duplicate numbering) rewriting units saved before
  normalization with `units::normalize_measurement` (G, gram, gr → g; litre(s) → l; cl, dl →
  ml with the quantity converted; spoons in words → tbsp / tsp; count units lowercased);
  idempotent, logged.
- How to validate: DB test on the spellings found in production on 2026-10-29; a second run
  changes nothing.

### Task U8.4: The `/unites` command and the preference (<= 1 hour)
- [x] Done (2026-10-29): migration 5, `db::unit_view` / `set_unit_view`, `bot::unit_choice` (chooser, `unit_view:<view>:<recipe>`), `home::keep_at_bottom`. Manual test on staging pending.
- Description: migration 5 adds `users.unit_view` (default `french`); `/unites` and `/units` in
  the parser and the menu; the chooser at the bottom (four views, the current one ticked, 📚);
  a choice is saved, the chooser becomes the line "⚖️ Unités : …" and the card that was at the
  bottom before comes back in the new view (or the list).
- How to validate: migration test from version 4; parsing and menu tests; manual test in
  Telegram.

### Task U8.5: Cards in the user's view (<= 1 hour)
- [x] Done (2026-10-29): `render_recipe_card` takes the view, `cards::render` reads it. Manual test on staging pending.
- Description: `cards::render` uses the user's view (opening, refresh after a rename or an
  edit, back to the card), with the line "⚖️ Vue …, valeurs arrondies" when something was
  converted; the review and the editing lists stay as saved.
- How to validate: renderer tests; manual test of the four views on staging.

### Review gate RU8
- [x] Done (2026-10-29), see the review log. Manual test of the four views on staging pending.

## Phase U9: Linked Recipes (user request of 2026-11-02)

Validated design and wireframes: [linked-recipes.md](linked-recipes.md) (it replaces the
ingredient sections of 2026-10-30, [ingredient-sections.md](ingredient-sections.md)). A photo
with several sections becomes several recipes, linked both ways and listed at the end of each
card: "Malva pudding" and "Malva pudding (sauce)".

### Task U9.1: Sections read from the photo (<= 1 hour)
- [x] Done (2026-11-02): `section` in the prompt and the schema, `ExtractedIngredient.section`
  and `MeasurementMatch.section` (review only), cut to 50 characters by the mapping.

### Task U9.2: Parts and names (<= 1 hour)
- [x] Done (2026-11-02): `src/recipe_parts.rs` (`split_parts`: two to five parts, headings
  grouped by cleaned title, lines under no heading before the first one are the dish;
  `arrange`; `section_title`: "Pour la sauce :" → "sauce"; `part_names`; `short_name` for
  buttons), unit tests.

### Task U9.3: The review in parts (<= 1 hour)
- [x] Done (2026-11-02): parts in the review text and buttons, in order; retyped lines keep
  their part and added ones join the last. "🧩 Une seule recette" was removed after the user's
  test (confusing).

### Task U9.4: Saving linked recipes (<= 1 hour)
- [x] Done (2026-11-02): migration 6 `recipe_links`, `db::save_recipe_parts` (one transaction,
  unique names, every pair linked), one history line per recipe; DB test (names, both ways,
  owner, delete).

### Task U9.5: Linked recipes on the card (<= 1 hour)
- [x] Done (2026-11-02): "🔗 Recettes liées : …" and a 🔗 button per linked recipe
  (`recipe_link:<id>`, from the card at the bottom only), on every card keyboard
  (`cards::card_keyboard`). Manual test on staging pending.

### Review gate RU9
- [x] Done (2026-11-02), see the review log. The user tested a sectioned photo on staging:
  "nickel ça marche".

