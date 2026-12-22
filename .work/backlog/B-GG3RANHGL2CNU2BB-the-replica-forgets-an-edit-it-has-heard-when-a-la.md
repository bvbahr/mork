---
created: 2026-12-22
---

# B-GG3RANHGL2CNU2BB The replica forgets an edit it has heard when a later gap clears its queue

## Why
The verification of task/aim-heard (briefs/aim-heard-verify-result.md on the shelf). A chunk is held at 0, version 2 is missed, the repair at 2 waits, and an edit at 3 is heard: `Replica::voxel` gives the edit. A digest at 5 after a missed 4 makes `reconcile` clear the queue (`core/src/replica.rs`); a full queue or a newer parcel may do it too. Until the chunk asked for is held, the aim then reads the voxel as it was before the edit, once the repair at 2 is installed a block that the server has said is gone. It is so for anyone's edit, needs two gaps close together, and ends when the chunk arrives.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Seen by reading and not yet by a test. First a test that reads the voxel at each step, after the repair's install too. Then either the voxels of the edits dropped are kept until a chunk at least as new is held, in bounded room, or the aim takes such a voxel for not known until then. Touches the edit queue of D-X64KZJS6PXJEYSZI and D-A3PKFAYI5N7Q5QMI.
