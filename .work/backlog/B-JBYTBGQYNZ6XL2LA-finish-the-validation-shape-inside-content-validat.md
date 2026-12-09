---
created: 2026-12-09
priority: '3'
---

# B-JBYTBGQYNZ6XL2LA Finish the validation shape inside content validators

## Why
D-P47MGYQK4IQPVQZO gives content validation one shape, and task/validate-one-way removed the old names, but three parts of the shape are not yet applied everywhere. A reader who copies the nearest validator copies the exception.

## Notes
- From overarching review 7 (F5).
- core/src/content/ui.rs: UiLookContent::validate writes its parent's `look.` prefix itself; it returns its own field names and the parent adds `look.` (the message stays the same).
- core/src/world/worldgen.rs (the shape fields) and core/src/content/view.rs (field of view, near plane) each have their own inclusive-range check and formatter; use `between` (core/src/content/mod.rs) for the inclusive bounds, keep open intervals and cross-field checks as they are.
- core/src/content/assets.rs (asset-pack names), view.rs (viewpoint names) and ui.rs (script paths) judge bare values inline; each gets its own free validate_<noun>, keeping its grammar.
- Overarching review 12, finding 5: the key the author edits is lost in places. tools/content/src/lib.rs reports a missing asset pack by model only and tick failures as 'actor kind {number}' (HabitusTable::validate_against_tick), while ActorsContent::validate says 'actor kind {key}'; player_text.rs debug-prints the Rust variant (ServerFull) where the file says server_full. Name the actor key while the keyed map is at hand; take the field name from one place beside text(), not a hand-kept list; test the returned names, not is_err().
