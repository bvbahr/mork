---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - core/src/content/mod.rs has `at_least(name, value, least)`, the least-only form of `between` for a count or a measure, refusing as `{name} {value} is outside {least}..` in the same wording as `between`'s `{least}..={most}`; no check in core names its type's maximum as `most`
  - '`RoleMap::validate` counts its gaits with `at_least("gaits", self.gaits.len(), 1)`, and both its callers (`DollContent::validate` and the doll loader''s `read_clips`) prefix its refusals with `clips.`, so a refusal names the key a modder writes (`clips.gaits`)'
  - '`PitchSharesContent::validate` counts its bones with `at_least("share_percent", self.share_percent.len(), 1)`; the total of 100 already bounds the count; what dolls.json accepts does not change'
  - rg -n 'names no|is empty|at least one' core/src/content finds no worded refusal of an empty list; each remaining hit is either no refusal or a bare value's length, which D-P47MGYQK4IQPVQZO gives its own wording, and the report says which and why
  - every `between(name, value, 1, most)` in core is `within(name, value, most)`, so "from 1" is spelled one way; `within` takes any integer
  - 'tests: the dolls content tests refuse an empty gaits list (`clips.gaits 0 is outside 1..`) and an empty share_percent (`share_percent 0 is outside 1..`) exactly; core/tests/doll.rs takes the new wording with `clips.`; targeted local tests pass'
  - ci.yml's linux and windows jobs pass on task/count-least
  - the report shows each refusal before and after, and Harvest carries the D-P47MGYQK4IQPVQZO amendment as exact record text
---

# task/count-least

## Purpose
Give D-P47MGYQK4IQPVQZO a shape for a value that must be some and has no upper bound, and move the worded emptiness refusals and the type's-maximum bounds in content validation onto it, so a count refuses one way and in one wording.

## Scope
In: `between`'s least-only form in core/src/content/mod.rs; dolls.rs's gaits and share_percent and the doll loader's prefix; the checks that wrote "no upper end" as `u32::MAX` (client.rs visit, view.rs measure); every `between(.., 1, ..)`, which becomes `within`; their tests (core/src/content/dolls.rs, core/tests/doll.rs).
Out: what content accepts, digests and identities; a bare value's length (a text's or a name's bytes), which D-P47MGYQK4IQPVQZO gives its own wording (`release is empty` stays); the gait-count limit RoleMap deliberately does not set.

## Context & constraints
task/count-between moved dolls' and blocks' entry counts onto `between` and left gaits and share_percent, which have a lower bound and no upper one of their own. `within` is `between` from 1. share_percent's count is bounded by the total of PITCH_SHARES_PERCENT (each share at least 1), which the check already refuses, so `at_least` accepts nothing new.

### Origin
Promoted from backlog: B-DRAFZJBFBQTDWGMY D-P47M has no shape for a count that must be some with no upper bound

### Why
D-P47MGYQK4IQPVQZO has no shape for a count that must be some and has no upper bound: dolls.rs's gaits ("the role map names no gait"; RoleMap deliberately sets no gait-count limit) and share_percent ("share_percent names no bone"; already bounded by PITCH_SHARES_PERCENT, since each share is at least 1 and they total 100) refuse an empty list in words of their own.

### Notes
- From task/count-between. Settle the shape on the decision (a consequence allowing a worded emptiness refusal, or a least-only helper), then apply it; share_percent alone could be counted 1..=PITCH_SHARES_PERCENT without changing what is accepted.
- The review (scratchpad U-DWZNAGPSPKMKR7R4-review.md): fix, then merge. Applied its Must, its three Shoulds (the u32 `between(.., 1, ..)` sites done here rather than left as backlog) and Nit 1 (share_percent through `at_least`).


## Next
CI is green on run 48265895738 after the review's fixes. The lead harvests and finalizes.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: core/src/content/mod.rs `at_least` refuses as `format!("{name} {value} is outside {least}..")`, documented as "whether a count or a measure"; client.rs `at_least("visit.ticks", .., 1)`, `at_least("visit.timeout_ms", .., 1)` and view.rs `at_least("measure.least_frames", .., LEAST_MEASURED_FRAMES)` replace `u32::MAX` as `most`; rg 'u32::MAX\)\?' core/src/content finds no check
- criterion 2: dolls.rs `RoleMap::validate` calls `at_least("gaits", self.gaits.len(), 1)`; a duplicate reads `gaits names <clip> twice`; `DollContent::validate` maps the refusal to `clips.{why}` as it maps pitch's to `pitch.{why}`, and core/src/actors/doll.rs `read_clips` (given `&doll_content.clips`) to `doll <name>: clips.{why}`
- criterion 3: `PitchSharesContent::validate` calls `at_least("share_percent", self.share_percent.len(), 1)`, no cast and no comment; the test shows 101 bones of 1 refused by the total, `share_percent adds up to 101, not 100`, so the count stays bounded; no content, pin or identity file changes
- criterion 4: rg 'names no|is empty|at least one' core/src/content finds ui.rs:68 and :141 and worldgen/world.rs:41, comments, no refusal; assets/validate.rs:11 `release is empty`, the length of a text (the release tag), not a count of entries, kept as is (the lead's call)
- criterion 5: `between(.., 1, ..)` became `within` at server.rs (world.sim_reach.horizontal_m, .vertical_m, world.load_ticks), view.rs (camera.viewpoints), client.rs (blend_per_s, carry_ms, world.spare_slots), actors/validate.rs (kinds), worldgen/validate.rs (roles.walls), ui.rs (script_keeps_kib) and world/worldgen.rs (overhang, cave_skin, subsoil_depth, door_height, wall_kinds); their messages do not change (`within` words as `between` from 1); rg 'between\([^;]*, 1,' core finds none
- criterion 6: dolls::tests::a_doll_plays_some_gaits_each_once (one gait accepted; `[]` refused as `doll kind test:player: clips.gaits 0 is outside 1..`; a duplicate as `doll kind test:player: clips.gaits names motion/walk twice`); each_direction_s_pitch_shares_are_each_some_and_make_the_whole asserts `doll kind test:player: pitch.<direction>.share_percent 0 is outside 1..` exactly; core/tests/doll.rs takes `clips.gaits 0 is outside 1..` and `clips.gaits names doll_locomotion/walk twice`. Local: `cargo test -p mork-core --lib content::dolls` 6 passed; `--test doll` 22 passed; `--lib content` 38 passed and 3 failed on the shared build folder's stale base content (built before door_height), not this change; CI builds it fresh
- criterion 7: ci.yml run 48263721620 on 518c2dcb green (linux: check, test, pinned assets, scenarios; windows), before the review's fixes; ci.yml run 48265895738 on 22e23443, after the fixes and the merge of origin/main, green (linux, windows)
- criterion 8, before and after:
  - gaits empty, in dolls.json: `doll kind test:player: the role map names no gait` → `doll kind test:player: clips.gaits 0 is outside 1..`
  - gaits empty, at doll load: `doll <name>: the role map names no gait` → `doll <name>: clips.gaits 0 is outside 1..`
  - gaits duplicate, in dolls.json: `doll kind test:player: duplicate gait motion/walk` → `doll kind test:player: clips.gaits names motion/walk twice`; at doll load likewise with `doll <name>: `
  - share_percent empty: `doll kind test:player: pitch.up.share_percent names no bone` → `doll kind test:player: pitch.up.share_percent 0 is outside 1..`
  - visit.ticks 0: `visit.ticks 0 is outside 1..=4294967295` → `visit.ticks 0 is outside 1..`; visit.timeout_ms likewise
  - measure.least_frames 99: `measure.least_frames 99 is outside 100..=4294967295` → `measure.least_frames 99 is outside 100..`

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-P47MGYQK4IQPVQZO. In ## Decision, replace "numbers use `between` or `within`, and a count of entries is a number, named by its list's field." with "numbers use `between`, `within` (from 1, never `between` from 1) or `at_least` (no upper end, never the type's maximum as `most`), and a count of entries is a number, named by its list's field; a list that must not be empty is a count, never refused in words of its own. A text's length is no count: the text's own check words it." Add `core/src/content/mod.rs#at_least` to refs.
- [x] backlog: assets.json's release is checked inline as "release is empty", not through a validate_<noun> worded as the other texts are
- [x] process: the code commit 518c2dcb went in without its STATE.md evidence, which followed in a3a6645b
- [x] perf: no runtime change (validation runs once at content load; each check is still one or two comparisons, through at_least or within); nothing measured

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 review: fix, then merge; fixes applied
- 2026-12-09 harvested: D-P47M amended with ref; the release check backlogged; process: one code commit went without its STATE.md, a slip the rule already covers, nothing to change. perf: no runtime change, nothing measured
- 2026-12-09 phase execute → finalize
