---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - core/src/content/mod.rs has `at_least(name, value, least)`, the least-only form of `between`, refusing as `{name} {value} is outside {least}..` in the same wording as `between`'s `{least}..={most}`
  - '`RoleMap::validate` counts its gaits with `at_least("gaits", self.gaits.len(), 1)`, and `DollContent::validate` prefixes the role map''s refusals with `clips.`, so a dolls.json refusal names the key a modder writes (`clips.gaits`)'
  - '`PitchSharesContent::validate` counts its bones with `within("share_percent", self.share_percent.len(), PITCH_SHARES_PERCENT)`; what dolls.json accepts does not change'
  - rg -n 'names no|is empty|at least one' core/src/content finds no worded refusal of an empty list; each remaining hit is either no refusal or a bare value's length, which D-P47MGYQK4IQPVQZO gives its validate_<noun>, and the report says which and why
  - 'tests: the dolls content tests refuse an empty gaits list (`clips.gaits 0 is outside 1..`) and an empty share_percent (`share_percent 0 is outside 1..=100`); core/tests/doll.rs takes the new wording; targeted `cargo test -p mork-core content` passes locally'
  - ci.yml's linux and windows jobs pass on task/count-least
  - the report shows each refusal before and after, and Harvest carries the D-P47MGYQK4IQPVQZO amendment as exact record text
---

# task/count-least

## Purpose
Give D-P47MGYQK4IQPVQZO a shape for a count that must be some and has no upper bound, and move the worded emptiness refusals in content validation onto it, so a count refuses one way and in one wording.

## Scope
In: `between`'s least-only form in core/src/content/mod.rs; dolls.rs's gaits and share_percent; any other worded refusal of an empty list in core/src/content; their tests (core/src/content/dolls.rs, core/tests/doll.rs).
Out: what content accepts, digests and identities; a bare value's length (a text's or a name's bytes), which D-P47MGYQK4IQPVQZO gives its `validate_<noun>`; the gait-count limit RoleMap deliberately does not set.

## Context & constraints
task/count-between moved dolls' and blocks' entry counts onto `between` and left gaits and share_percent, whose lower bound has no upper one in the first case. `within` is `between` from 1. share_percent is already bounded by PITCH_SHARES_PERCENT (each share at least 1, totalling 100), so it takes `within` without accepting anything new.

### Origin
Promoted from backlog: B-DRAFZJBFBQTDWGMY D-P47M has no shape for a count that must be some with no upper bound

### Why
D-P47MGYQK4IQPVQZO has no shape for a count that must be some and has no upper bound: dolls.rs's gaits ("the role map names no gait"; RoleMap deliberately sets no gait-count limit) and share_percent ("share_percent names no bone"; already bounded by PITCH_SHARES_PERCENT, since each share is at least 1 and they total 100) refuse an empty list in words of their own.

### Notes
- From task/count-between. Settle the shape on the decision (a consequence allowing a worded emptiness refusal, or a least-only helper), then apply it; share_percent alone could be counted 1..=PITCH_SHARES_PERCENT without changing what is accepted.


## Next
CI is green on run 48263721620. The lead reviews, harvests and finalizes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: core/src/content/mod.rs `at_least` refuses as `format!("{name} {value} is outside {least}..")`, `between`'s wording with the upper end left off; `within` is now generic over an integer (`From<u8>`) so a list's length needs no conversion
- criterion 2: dolls.rs `RoleMap::validate` calls `at_least("gaits", self.gaits.len(), 1)`; a duplicate reads `gaits names <clip> twice`; `DollContent::validate` maps the role map's refusal to `clips.{why}`, as it maps pitch's to `pitch.{why}`
- criterion 3: `PitchSharesContent::validate` calls `within("share_percent", self.share_percent.len(), PITCH_SHARES_PERCENT as usize)`; more than 100 bones already failed the per-share (each at least 1) or total (100) check, so nothing newly refused; no content, pin or identity file changes
- criterion 4: rg 'names no|is empty|at least one' core/src/content now finds: ui.rs:68 and :141 and worldgen/world.rs:41, comments, no refusal; assets/validate.rs:11 `release is empty`, the length of a text (the release tag), not a count of entries, which D-P47MGYQK4IQPVQZO gives a bare value's own wording, as validate_player_text, validate_asset_pack_name and validate_script_source word theirs; left as is
- criterion 5: dolls::tests::a_doll_plays_some_gaits_each_once (one gait accepted; `[]` refused as `doll kind test:player: clips.gaits 0 is outside 1..`; a duplicate as `doll kind test:player: clips.gaits names motion/walk twice`); each_direction_s_pitch_shares_are_each_some_and_make_the_whole takes `share_percent 0 is outside 1..=100`; core/tests/doll.rs a_role_with_no_clip_is_refused takes `gaits 0 is outside 1..`, duplicate_reversed_and_equal_speed_gaits_are_refused `gaits names doll_locomotion/walk twice`. Local: `cargo test -p mork-core --lib content::dolls` 6 passed; `--test doll gait` 3 passed, `a_role_with_no_clip` 1 passed. `cargo test -p mork-core --lib content`: 38 passed, 3 failed, all three (the_base_set_is_valid, ui script folder, worldgen roles) reading the shared build folder's base content built before door_height (03:11), not this change; CI builds the content fresh
- criterion 6: ci.yml run 48263721620 on 518c2dcb green (linux: check, test, pinned assets, scenarios; windows)
- criterion 7, before and after:
  - gaits empty, in dolls.json: `doll kind test:player: the role map names no gait` → `doll kind test:player: clips.gaits 0 is outside 1..`
  - gaits empty, at doll load: `doll <name>: the role map names no gait` → `doll <name>: gaits 0 is outside 1..`
  - gaits duplicate, in dolls.json: `doll kind test:player: duplicate gait motion/walk` → `doll kind test:player: clips.gaits names motion/walk twice`
  - share_percent empty: `doll kind test:player: pitch.up.share_percent names no bone` → `doll kind test:player: pitch.up.share_percent 0 is outside 1..=100`

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: amend D-P47MGYQK4IQPVQZO. In ## Decision, replace "numbers use `between` or `within`, and a count of entries is a number, named by its list's field." with "numbers use `between`, `within` (from 1) or `at_least` (no upper end), and a count of entries is a number, named by its list's field; a list that must not be empty is a count, never refused in words of its own. A text's length is no count: the text's own check words it." Add `core/src/content/mod.rs#at_least` to refs.
- [ ] perf: no runtime change (validation runs once at content load; an emptiness test became one comparison through at_least or within each); nothing measured

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
