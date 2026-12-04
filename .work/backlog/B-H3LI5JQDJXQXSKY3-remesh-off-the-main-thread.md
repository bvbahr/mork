---
created: 2026-12-04
---

# B-H3LI5JQDJXQXSKY3 Remesh off the main thread

## Why
Remeshing streamed chunks runs on the main thread: p99 3.1–3.4 ms per frame on turd1 and rob1 when new chunks arrive, which shows as frame spikes.

## Notes
perf. Move remeshing to workers writing into client-owned memory (relates to B-PLICD25XCQC7W5OI); keep edit remeshes prompt.
