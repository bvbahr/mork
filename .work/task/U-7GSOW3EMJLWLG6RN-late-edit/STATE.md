---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A replica that holds a chunk at version 1 and hears edit 3 and then edit 2 reads both in the aim and the build preview at once, and a test that hears them so fails without it
  - 'What a chunk is built to and asked for is unchanged: no run is built over a missing edit, and the pool''s room and its release hold with edits heard late'
---

# task/late-edit

## Purpose
The player aims at the blocks that are there, also when an edit arrives after a newer one of its chunk.

## Scope
In: what the aim and the build preview read of the edits heard
Out: what a prediction stands on; when a chunk is asked for whole, which main decides wrongly after a late digest and has done before this change (its own backlog item)

## Context & constraints
Re-scoped 2026-12-23, after the fix round's verification left three findings open (briefs/late-edit-verify-result.md on the shelf). Edits kept for the aim alone shared the pool that runs are built from, so held long enough they could take a run's room. They get a pool of their own instead: then what is built and asked for is unchanged by construction, and a full pool of theirs costs only what main does today. The finding on the late digest is main's own fault and leaves this task.

### Origin
Promoted from backlog: B-K3I63VRVCAQTYAHU The aim ignores an edit that arrives after a newer one of its chunk

### Why
Lose version 1 of a chunk, hear 3, then hear 2, which broke the block the player aims at: 2 is dropped, since the server is known to be at 3, and the aim goes on at a block that is gone until the chunk asked for arrives. D-A3PKFAYI5N7Q5QMI says that the aim reads the edits it has heard.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- It takes a loss and a reordering in one chunk, and lasts as long as a refetch. Main did the same before task/edit-burst (`on_edit`, `unseen`), where any edit past a gap went unread; since then those that come in order are read.
- Found by the verification of task/edit-burst (2026-12-23, briefs/edit-burst-verify-result.md on the shelf), rated high there; let through as it is no worse than main.
- core/src/replica.rs#on_chunk_section. A mend keeps the queue sorted by version, or notes a late edit of a voxel no newer heard edit has touched; its test hears 3 and then 2.


## Next
On task/late-edit, 4951a775: a pool of their own for the edits only the aim reads. Its review found three faults, all in what follows a lost edit (briefs/late-edit-3-review-result.md on the shelf). The one fix round makes the rule simpler: after a loss the chunk keeps no such edits until a chunk that has the lost one is held, so it shows what main shows. Then one verification, and the merge. If a medium or high fault is left after that, the change is dropped and its item goes back to the backlog: main's fault is rare and lasts a refetch. At the close D-A3PKFAYI5N7Q5QMI's last sentence is replaced and D-LDJ3B6AJMREL5QJO's words on one view are amended.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
