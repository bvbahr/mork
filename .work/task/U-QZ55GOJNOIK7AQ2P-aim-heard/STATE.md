---
phase: execute
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - '`Replica::heard` and `Entry::heard_version` follow one rule: edits count only while contiguous from `resident` and while the entry does not need a full chunk.'
  - The doc comment on `Replica::heard_version` says what that rule reflects.
  - A unit test of `Overlaid::block` with a post-repair edit of the same voxel queued behind a held repair parcel fails on the old rule.
---

# task/aim-heard

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-SAIZNT6Z4KEXJUW3 The aim's heard block and heard version follow one rule

### Why
The aim reads edits heard ahead of the chunk's rebuild (D-A3PKFAYI5N7Q5QMI), and a predicted build is shown until the replica has heard its version. `Replica::block` (through `Replica::heard`) takes any queued edit newer than the chunk held, while `Entry::heard_version` counts only edits contiguous from `resident` and neither looks at `needs_full`: behind a held repair the two disagree, so `Overlaid::block` can lay an older landed build over a newer edit of the same voxel in `CoreApi::aim` (D-X64KZJS6PXJEYSZI: versioned state is the truth).

### Done-when
- `Replica::heard` and `Entry::heard_version` follow one rule: edits count only while contiguous from `resident` and while the entry does not need a full chunk.
- The doc comment on `Replica::heard_version` says what that rule reflects.
- A unit test of `Overlaid::block` with a post-repair edit of the same voxel queued behind a held repair parcel fails on the old rule.

### Notes
- Overarching review 48, finding 2. Code: `core/src/replica.rs#Replica::heard`, `core/src/replica/collision.rs#heard_version`, `core/src/predict/view.rs#Overlaid`, `core/src/predict/builds.rs#written`; `needs_full` also stays set after a same-version hash mismatch in `on_digest`.
- slice/predict-build (U-MTZREF7D7WPMUOWO) may fold this in.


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
