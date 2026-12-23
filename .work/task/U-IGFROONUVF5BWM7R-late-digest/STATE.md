---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A digest older than what the client has already been told of a chunk never makes that chunk current: a test drives a failed install followed by a delayed digest, and fails without the fix.'
  - 'A chunk so held is read by no prediction until it is current again, and is always asked for or healed: no order of digests, edits and failed installs leaves it stuck.'
---

# task/late-digest

## Purpose
A client that was told of a newer version of a chunk goes on knowing it, so no late digest makes prediction walk on a block that is gone.

## Scope
In: what the replica remembers of the server's word when an install fails, and when a held chunk counts as current.
Out: the wire format, how often a server is asked again after a chunk that did not build, the aim's reading of heard edits (task/late-edit).

## Context & constraints
Stands on task/late-edit (95c8c7da). A server at fault must still not be asked in a tight loop: that is why a failed install forgets its word.

### Origin
Promoted from backlog: B-D7OAZXGAZPYV6UDR A digest that comes late makes a chunk current again though a newer edit of it was heard

### Why
Prediction then walks on a block the client has been told is gone, until the next digest or the chunk sent whole.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- Hold a chunk at 1, hear a digest of 4, let the install of 4 fail, then get a delayed digest of 1: `reconcile` in core/src/replica.rs finds the held version equal to the server's word and clears `needs_full`. A failed install forgets the server's word, so nothing says that 4 was ever told.
- It takes a failed install and a reordered digest in one chunk. Main did this before task/late-edit (seen on main at d1b0bcac).
- Found by the verification of task/late-edit (2026-12-23, briefs/late-edit-verify-result.md on the shelf), rated high there.


## Next
Merge task/late-digest (20ca6483) after task/late-edit: ancestry-in past late-edit's squash, CI, a counted merge; then harvest and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The review of 741de080: OPEN 2 (1 high, 1 medium), both real and mended at ab84bb4b and 20ca6483, each with its fault seen: a chunk told to differ by a whole hash stays behind until that hash, at the held version, is the held one, through a repair's install and its failure too; the random test's end asks for the last version. check, analysis and the suite pass (2174). Left as it is: a differing whole hash that folds the same, on a chunk not yet known to differ, is read until the next comparison.
- The verification at 20ca6483: OPEN 1, rated high, judged by the lead as below medium. The unsafe read is closed; after a failed repair of a chunk whose hash folds like the server's, an older digest lets the client ask again but asks nothing itself, so the chunk waits for the server's next word of it. That is the wait every failed install has by design, and the word comes: the server's digests go round every chunk followed (server/src/sim.rs#next_digests), and a_chunk_known_to_differ_stays_so_through_a_failed_repair_of_a_like_fold asks at the next one. Prediction does not read the chunk meanwhile. Ready to merge after task/late-edit.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
