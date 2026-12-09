---
phase: execute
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
In: core/src/content (ui, view, assets, actors, player texts), core/src/world/worldgen.rs, tools/content/src/lib.rs, and the tests that match their messages.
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
Apply the Notes site by site, then dispatch CI on the branch.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
