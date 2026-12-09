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
Add `at_least`, move gaits and share_percent onto the count helpers, update the tests, push and run CI.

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
