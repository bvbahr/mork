---
created: 2026-12-09
---

# B-MJPCCDU43GLLUEGS The stamp as JSON rather than line-per-part text

## Why
The stamp is a record the harness writes and reads back. task/harness-language's step 1 kept its line-per-part text, to change one thing at a time. As JSON it is read by a parser rather than by matching lines, and a new part needs no rule of its own for where its line ends.

## Notes
- After step 1 (merged). serde_json comes with it, from Cargo.lock with the features the workspace builds it with, and the harness's build ceiling must still hold.
- Every reader of a stamp moves with it: the harness's stamp.rs and verdict.rs, deploy's logs-hold, and any script or doc that reads a stamp's lines. Stamps already written stay readable, or are named as the old format.
