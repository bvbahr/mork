---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'every content validator follows D-P47MGYQK4IQPVQZO''s shape: a child returns its own field names and the parent prefixes; inclusive bounds through between; bare values through their own validate_<noun>'
  - 'every content error names what the author edits: the actor''s key, not its number; the JSON field (server_full), not the Rust variant'
  - tests check the returned names, not just is_err()
  - CI green
---

# task/validation-shape

## Purpose
Bring the content validators that still stray from D-P47MGYQK4IQPVQZO's shape into it, and make every content error name what the author edits, so that the nearest validator is a safe one to copy.

## Scope
In: core/src/content (ui, view, assets, actors, player texts), core/src/world/worldgen.rs, tools/content/src/lib.rs, server/src/main.rs, and the tests that match their messages.
Out: capi and client/src/platform.c (task/player-folder is editing them); validators that already follow the shape; message wording beyond what the Notes name.

## Context & constraints
D-P47MGYQK4IQPVQZO is the shape. Messages change wording only where the Notes say; any test or script matching an error text follows.

### Origin
Promoted from backlog: B-JBYTBGQYNZ6XL2LA Finish the validation shape inside content validators

### Why
D-P47MGYQK4IQPVQZO gives content validation one shape, and task/validate-one-way removed the old names, but three parts of the shape are not yet applied everywhere. A reader who copies the nearest validator copies the exception.

### Notes
- From overarching review 7 (F5).
- core/src/content/ui.rs: UiLookContent::validate writes its parent's `look.` prefix itself; it returns its own field names and the parent adds `look.` (the message stays the same).
- core/src/world/worldgen.rs (the shape fields) and core/src/content/view.rs (field of view, near plane) each have their own inclusive-range check and formatter; use `between` (core/src/content/mod.rs) for the inclusive bounds, keep open intervals and cross-field checks as they are.
- core/src/content/assets.rs (asset-pack names), view.rs (viewpoint names) and ui.rs (script paths) judge bare values inline; each gets its own free validate_<noun>, keeping its grammar.
- Overarching review 12, finding 5: the key the author edits is lost in places. tools/content/src/lib.rs reports a missing asset pack by model only and tick failures as 'actor kind {number}' (HabitusTable::validate_against_tick), while ActorsContent::validate says 'actor kind {key}'; player_text.rs debug-prints the Rust variant (ServerFull) where the file says server_full. Name the actor key while the keyed map is at hand; take the field name from one place beside text(), not a hand-kept list; test the returned names, not is_err().


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The Fable review's fixes (list lengths through between, the server's keyed tick check, named_text! pinned to the JSON keys, MIN_/MAX_ bounds in view.rs, the manifest's sentence for a missing asset pack) are in and CI is green; the lead merges.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Shape: `UiLookContent::validate` returns its own field names and `UiContent::validate` adds `look.` (message unchanged). `MorkShape::validate` (core/src/world/worldgen.rs) and `MorkWorldgen::validate_against_blocks`' `wall_kinds`, view.rs's `fov_y_degrees`, `camera.near_m` and the three `actor_light` scales go through `between`, as do the list lengths (`kinds`, `camera.viewpoints`, `roles.walls`, `asset_packs`); the open intervals (fog, light) stay. Bare values have their own `validate_asset_pack_name` (assets.rs), `validate_viewpoint_name` (view.rs) and `validate_script_path` (ui.rs), each with its grammar kept.
- Names: `ActorsContent::validate_against_tick` and `validate_against_assets` name the actor key (`actor kind <key>: …`); tools/content/src/lib.rs calls them in place of the habitus table and its own model check, and server/src/main.rs checks the tick by key once the actors load. A missing asset pack reads as the manifest's does (`… is in asset pack <p>, which the assets do not list`). `HabitusTable::validate_against_tick` stays for the options `Server::start` is handed, which hold no keys. Player texts: `DeclineContent::named_text` and `StartFailureContent::named_text` give each field's name through `named_text!`, which takes it from the field itself (`stringify!`, the structs take no serde rename), beside `text()`, so the error says `the text for server_full`.
- Tests assert the returned message or its leading names: ui (`look.text_px`, script path), assets, view (`camera.near_m`, `fov_y_degrees`, `actor_light.*`, viewpoint name), worldgen (`shape.storey`, `shape.door_height`, `shape.cave_skin`, `wall_kinds`), actors (key on habitus, tick and assets), list lengths (one message per site), declines and start failures (field names, and a JSON object keyed by them parses, so each name is the file's key), tools/content's actors test (whole message with the key).
- Locally, targeted: `cargo test -p mork-core --lib content::` 38 passed, `worldgen` 4 passed, `cargo test -p mork-content` all passed, server's `options_the_content_s_own_checks_refuse_start_nothing` passed.
- CI green: run 48235048212 on f862a2e0 (linux check and test, windows); after the review's fixes and origin/main merged, run 48236878690 on 19b2f3f4 green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-P47MGYQK4IQPVQZO gains: a count of entries is a number: between, named by its list's field.
- [x] perf: no performance surface: validation runs once per content load and in the build; the bounds are the same comparisons, now through between; text() gains one tuple and no allocation.
- [x] decision: D-P47MGYQK4IQPVQZO: a table of player texts names a field by the field itself (`named_text!`), not by a hand-kept list or the Rust variant; add `core/src/content/actors.rs#validate_against_tick` to its refs as the keyed form.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 phase execute → finalize
