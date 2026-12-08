---
created: 2026-12-04
---

# B-ZD6EKICRGMLAYAMH Cache or cheapen regenerating unedited chunks for the server's answers

## Why
Every non-full want outside the chunks the sim holds regenerates its chunk to answer the hash. Off-tick work p99 stays under 0.7 ms on rob1, so it is cheap today, but it grows with the view distance and the player count.

## Notes
perf. With the unbounded hash cache gone, the server regenerates an unedited chunk for every non-full want to answer its hash; a bounded cache sized from content is the likely answer.
- The sim-resident pool around players exists (server/src/residency.rs, was B-TNUSO73AGY5D2FU2) and spares builds and collision a regeneration, but answers no hashes; answering wants near players from it is part of this item.
