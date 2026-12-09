---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - dolls.json's entry count is checked by `between("kinds", self.kinds.len(), 0, MAX_ACTOR_KINDS)` and blocks.json's by `between("blocks", self.blocks.len(), 0, MORK_BLOCK_KINDS - 1)`, with a comment that air takes the one id left; no hand-written count message is left in dolls.rs or blocks.rs
  - the field named on refusal is the key a modder writes (`kinds` in dolls.json, `blocks` in blocks.json), checked against the Jsonnet in content/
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
Push the branch and run ci.yml on it.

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
