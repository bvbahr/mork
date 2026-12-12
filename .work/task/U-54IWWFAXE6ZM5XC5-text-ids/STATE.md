---
phase: execute
parent: U-EYF5V55I3D7NBFHE
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - every player-facing string the content holds today (decline and start-failure texts, UI labels) is an id; a test fails on a player-facing string left in place
  - one text table per language in local content holds the texts by id, with a test that every id an entry or UI script names resolves in the base language
  - the client shows the same texts as before, checked by the existing UI and join tests
  - mise run check and mise run test pass; branch CI passes
---

# task/text-ids

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-F44HXGHEBKEOPOSJ Player-facing content strings become ids into per-language text

### Why
D-KXNRJ3JUHPPXMNEZ decided player-facing strings are ids into local text, added when a screen needs them; content still holds player-facing strings in place (decline and start-failure texts, UI labels), and the retrofit touches every entry and every script that names one, so it costs least while the entries are few.

### Notes
From the founding review's negative space (riff review-1, Lens 3); the choice between ids and text in place is settled. What is left is the implementation: the texts keyed by id with one text table per language in local content, and the entries and UI scripts naming ids, done as screens need them. Before content grows past the shared-world milestone.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
