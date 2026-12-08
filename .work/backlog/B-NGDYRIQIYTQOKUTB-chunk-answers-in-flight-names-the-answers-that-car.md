---
created: 2026-12-08
---

# B-NGDYRIQIYTQOKUTB chunk_answers_in_flight names the answers that carry blocks

## Why
The protocol's chunk answer is any answer about a chunk, and capacity.answers_in_flight is documented as "Chunk answers one client may have…" (core/src/content/server.rs), yet chunk_answers_in_flight is the subset that carries a chunk's blocks. One phrase, two extents.

## Notes
From the second overarching review of 2026-12-08 (part 3, N17). The content field is the outlier: rename it (for example whole_chunk_answers_in_flight) and its doc, with the chunk and column message rename of the first review's N10 (Message::ChunkState and kin becoming ChunkAnswer and ColumnAnswer).
