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
The aim never takes an older build of the player's own for the block of a place where a newer edit has been heard.

## Scope
In: what the aim reads where a predicted build has landed and a newer edit waits behind a repair.
Out: collision, the mesh and the light, which read neither.

## Context & constraints
D-LDJ3B6AJMREL5QJO already promises that a landed entry never masks a later edit already heard.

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
The criteria's first rule does not do it (Evidence). Another is being built on task/aim-heard: a landed build yields to a heard edit of the same voxel newer than the build's own version, and heard and heard_version keep their rules. It replaces criteria 1 and 2, so it merges only on the owner's yes, asked in chat on 2026-12-22.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Probed with a real replica at b9bc1c95. With a gap (own place landed at 1, 2 missed, the repair held, a break heard at 3) the aim reads the placed block where the replica reads it gone: the fault. With one rule for both, the aim still reads it placed, and after a same-version hash mismatch it reads it placed too, where today it is rightly gone.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] process: D-A3PKFAYI5N7Q5QMI names Replica::block and Overlaid::block, which are voxel now; mend its ref and text with the merge
