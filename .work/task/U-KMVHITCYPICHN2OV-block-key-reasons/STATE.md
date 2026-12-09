---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the per-block check returns its own reason; the content caller names the block by its key and the table caller by its id, with no message parsing
  - tests check the key in the message for both emission faults and the opacity fault
  - CI green
---

# task/block-key-reasons

## Purpose
An invalid block is named by the key its modder wrote, whichever fault it has, because the caller that knows the name adds it rather than parsing the table's prose.

## Scope
In: `MorkBlock::validate` (core/src/world/block.rs) returns the block's own reason; `MorkBlockTable::validate` prefixes "block {id}: "; `BlocksContent::validate` (core/src/content/blocks.rs) checks each block and prefixes "block {key}: "; tests for both.
Out: any other content check, the C API's error codes.

## Context & constraints
D-P47MGYQK4IQPVQZO: a struct's message names its own fields and the caller adds the prefix; the per-entry prefix elsewhere is "<kind> {key}: " ("actor kind {key}: ", "doll kind {key}: ").

### Origin
Promoted from backlog: B-UTNSYI7UAKWH5JEE Name an invalid block at the boundary that knows its key

### Why
core/src/content/blocks.rs's validate turns the block table's numeric ids back into content keys by replacing "block {id} " in the table's English message. core/src/world/block.rs says both "block {id} is opaque" and "block {id}'s emission …", and only the first matches, so a block with too much emission is reported by its number, not the key the modder wrote. The caller owns the identifying prefix (D-P47MGYQK4IQPVQZO); parsing prose for it is the wrong shape.

### Notes
- From overarching review 7 (F3). The per-block check returns its own reason; the content caller adds the key and the table caller the id. Test the key for both emission faults (the test at core/src/content/blocks.rs checks only is_err() for excess emission).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: `MorkBlock::validate` returns "flags are …", "emission N is past 15" or "emission N would never leave it, as it is opaque"; `MorkBlockTable::validate` maps it to "block {id}: …" and `BlocksContent::validate` to "block {key}: …" over `in_id_order`, through `From<&BlockContent> for MorkBlock` (which `table()` uses too). The string replace is gone.
- Criterion 2: `content::blocks::tests::every_block_is_keyed_and_given_light_it_can_carry` asserts "block t:added: " starts the message for the too-bright and the opaque-emitter faults; `world::block::tests::a_block_that_cannot_be_is_named_by_its_id` asserts "block 1: " for the flags, too-bright and opaque-emitter faults. Targeted local `cargo test -p mork-core --lib block`: 17 passed.
- Criterion 3: CI run 48228556050 (ci.yml on task/block-key-reasons at b5829be9) succeeded, linux and windows.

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
- 2026-12-09 phase execute → finalize
