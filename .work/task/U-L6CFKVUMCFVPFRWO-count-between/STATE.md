---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - dolls.json's entry count is checked by `between("kinds", self.kinds.len(), 0, MAX_ACTOR_KINDS)` and blocks.json's by `between("blocks", self.blocks.len(), 0, MORK_BLOCK_KINDS - 1)`, with a comment that air takes the one id left; no hand-written count message is left in dolls.rs or blocks.rs
  - the field named on refusal is the key a modder writes (`kinds` in dolls.json, `blocks`, the pack's key that becomes blocks.json), checked against the Jsonnet in content/
  - a test per table holds both ends of its range (0 and the most accepted, one past refused) and the exact refusal naming the field, in the style of the actors and asset packs tests
  - 'what is accepted does not change: no golden pin, digest or identity test changes, and ci.yml''s linux and windows jobs pass on the branch'
  - the report lists every other hand-checked entry count in core/src/content and server/src, fixing only those of the same shape and small
---

# task/count-between

## Purpose
Make dolls' and blocks' entry counts refuse in the one shape D-P47MGYQK4IQPVQZO sets: a count of entries checked through `between`, named by its list's field, as actors, asset packs and viewpoints already are.

## Scope
In: `DollsContent::validate` and `BlocksContent::validate` in core/src/content, and their tests.
Out: what content accepts, content digests and identities, other checks of a bare value's length (bytes of a name or a script).

## Context & constraints
Both tables may be empty today; that stays. The upper bounds stay as they were: dolls at most `MAX_ACTOR_KINDS`, blocks at most `MORK_BLOCK_KINDS - 1` since air takes id 0.

### Origin
Promoted from backlog: B-HKCIQEOLQKY2NMD5 Dolls' and blocks' entry counts go through between

### Why
D-P47MGYQK4IQPVQZO has a count of entries checked as a number through `between`, named by its list's field; actors, asset packs and viewpoints are. core/src/content/dolls.rs and blocks.rs still hand-check their counts with messages of their own, so the same refusal reads three ways and the next table has two shapes to copy.

### Notes
From overarching review 14. dolls: `between("kinds", self.kinds.len(), 0, MAX_ACTOR_KINDS)`. blocks: `between("blocks", self.blocks.len(), 0, MORK_BLOCK_KINDS - 1)`, with a comment that air takes the one id left. Both tables may be empty today; keep that. Test both ends of each range and the field named on refusal. What is accepted does not change, so no content or identity change.


## Next
CI is green on run 48249038844 after the review's fixes. The lead harvests the unit and finalizes it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: dolls.rs DollsContent::validate and blocks.rs BlocksContent::validate call between with those bounds; blocks carries the comment that air takes the one id left; rg 'more than' core/src/content/{dolls,blocks}.rs finds nothing
- criterion 2: dolls.json's list is kinds (content/packs/mork.deadvox.libsonnet:17, mork.test.libsonnet:25, sets/test-doll.jsonnet:18); `blocks`, the pack's key that becomes blocks.json (content/packs/mork.natural-world.libsonnet:2 and the other block packs; BlocksContent is serde(transparent))
- criterion 3: tests dolls::the_doll_kinds_are_counted_to_the_actor_kinds (0 and 64 accepted, 65 refused as 'kinds 65 is outside 0..=64') and blocks::the_blocks_are_counted_to_the_palette_less_air (0 and 63 accepted, 64 refused as 'blocks 64 is outside 0..=63'); local cargo test -p mork-core --lib content::blocks content::dolls content::actors content::assets: 12 passed
- criterion 4: the diff touches only dolls.rs and blocks.rs and the unit's STATE; no pin, fixture or identity code changes; local identity/golden filter: 2 passed
- criterion 5: rg of len() comparisons and is_empty() in core/src/content and server/src: the only other entry counts are dolls.rs RoleMap gaits.is_empty() ('the role map names no gait') and PitchSharesContent share_percent.is_empty() ('share_percent names no bone'), lower bounds with no upper one, so not this shape; the rest (ui.rs script bytes, assets.rs and player_text.rs name bytes, mod.rs key bytes) are a bare value's length, which D-P47MGYQK4IQPVQZO gives its validate_<noun>; server/src/characters.rs:93 is a runtime capacity check, no content
- CI: ci.yml run 48246721398 on 29502e60 green (linux: check, test, pinned assets, scenarios; windows)
- CI after the review's fixes: ci.yml run 48249038844 on 7ad03301 green (linux, windows)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: D-P47MGYQK4IQPVQZO has no shape for a count that must be some and has no upper bound: dolls.rs's gaits ('the role map names no gait'; RoleMap deliberately sets no gait-count limit) and share_percent ('share_percent names no bone'; already bounded by PITCH_SHARES_PERCENT, since each share is at least 1 and they total 100) refuse an empty list in words of their own. Settle the shape on the decision (a consequence allowing a worded emptiness refusal, or a least-only helper), then apply it; share_percent alone could be counted 1..=PITCH_SHARES_PERCENT without changing what is accepted
- [x] perf: no runtime change (validation runs once at content load; two comparisons became one between call each); nothing measured

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: backlog B-DRAFZJBFBQTDWGMY. perf: no runtime change (validation runs once at content load; two comparisons became one between call each); nothing measured
- 2026-12-09 phase execute → finalize
