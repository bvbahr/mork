---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'core/src/protocol.rs''s refusal tests name by literal value, through Message::decode, each acceptance bound of is_well_formed: text bytes (space and DEL refused, ! and ~ accepted) in a build id and in an asset pack name, text after padding, an empty build id accepted, and the asset pack count (8 accepted, 9 refused)'
  - 'core/src/protocol.rs''s refusal tests name VoxelWidth::for_kinds'' bounds by literal value through an Announce: block_kinds 1 and 65536 decode, 0 and 65537 do not'
  - core/src/protocol.rs's pitch refusal test names pitch_is_valid's bound by literal value (16384 and -16384 decode, 16385 and -16385 do not), in an Input and in an Actors, without MAX_PITCH
  - PROTOCOL_SOURCES is unchanged, and the ci.yml run on task/refusal-bounds is green
---

# task/refusal-bounds

## Purpose
Make a change to what a decoder accepts, judged outside PROTOCOL_SOURCES (is_well_formed, pitch_is_valid, VoxelWidth::for_kinds), fail a test in protocol.rs, so that its fix there moves PROTOCOL_DIGEST (D-4Y4EBIKXBMFBDA77).

## Scope
In: protocol.rs's refusal tests: literal bounds for name text, block_kinds, the asset pack count and the pitch.
Out: widening PROTOCOL_SOURCES; changing the three functions; editing D-4Y4EBIKXBMFBDA77 (a Harvest line instead).

## Context & constraints
The golden pin holds the bytes a message is written as; the refusal tests hold what a decoder takes. Each test is a by-value table in the style of `an_announce_with_an_announcement_no_build_makes_is_refused`. Look::new (core/src/build.rs) also judges a decode outside the four files; its one refusal (a look of zeros) is already named by value in `an_input_that_names_what_its_build_does_not_is_refused`. The ColumnEdit height bound is judged in protocol.rs itself, from NO_TOP and MAX_Y, both carried by the golden pin's samples.

### Origin
Promoted from backlog: B-5AUJDW32AYIGCFR5 The wire's refusal tests pin what a decoder accepts by value

### Why
is_well_formed, pitch_is_valid and VoxelWidth::for_kinds decide which bytes decode, outside PROTOCOL_SOURCES, and protocol.rs's refusal tests name only some of their bounds by value (the pitch test follows MAX_PITCH). Two builds of one digest can then disagree on whether an Announce or an Input is readable; literal bounds in protocol.rs make such a change fail there and move the digest (D-4Y4EBIKXBMFBDA77).

### Notes
- Overarching review 13, finding 1 (Fable-verified). Not by widening PROTOCOL_SOURCES: those files carry much unrelated code, and every comment edit there would decline joins.
- Open by value today: name text (its space case is tested only in announcement.rs), block_kinds' upper bound, the pitch bound.


## Next
Write the literal bounds into protocol.rs's refusal tests.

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
