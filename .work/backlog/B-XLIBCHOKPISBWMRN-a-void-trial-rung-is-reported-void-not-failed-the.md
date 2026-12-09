---
created: 2026-12-09
priority: '2'
---

# B-XLIBCHOKPISBWMRN A void trial rung is reported void, not failed: the stamp's end and frame gates come after the verdict

## Why
A void trial rung tells the driver to retry; a failed one tells it to stop (slice/limits DESIGN.md, the void verdict). world.sh:34 and frames.sh:238 call `stamp.sh end` under `set -e`, so a governor or power line that changed during the run exits 1 before the verdict, and frames.sh's timing gates fail before its void check: a broken measurement reads as a broken workload.

## Notes
- Overarching review 10, finding 1. End the stamp through `budget_stamp_end`, as test.sh does, and judge void before any `frames_fail` gate; cover both (a changed power reading; a short window that also fails a frame gate) in stamp-test.sh. Keep genuine instrument failures distinct.
