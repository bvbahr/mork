---
created: 2026-12-23
---

# B-K3I63VRVCAQTYAHU The aim ignores an edit that arrives after a newer one of its chunk

## Why
Lose version 1 of a chunk, hear 3, then hear 2, which broke the block the player aims at: 2 is dropped, since the server is known to be at 3, and the aim goes on at a block that is gone until the chunk asked for arrives. D-A3PKFAYI5N7Q5QMI says that the aim reads the edits it has heard.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- It takes a loss and a reordering in one chunk, and lasts as long as a refetch. Main did the same before task/edit-burst (`on_edit`, `unseen`), where any edit past a gap went unread; since then those that come in order are read.
- Found by the verification of task/edit-burst (2026-12-23, briefs/edit-burst-verify-result.md on the shelf), rated high there; let through as it is no worse than main.
- core/src/replica.rs#on_chunk_section. A mend keeps the queue sorted by version, or notes a late edit of a voxel no newer heard edit has touched; its test hears 3 and then 2.
