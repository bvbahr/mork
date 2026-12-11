---
created: 2026-12-11
---

# B-FWUTYJNYDQZABGEG perf: attribute the client's content load by file, the doll's motions file first

## Why
task/first-frame times content's seed, footprint and load as launch marks of their own (24.0 to 25.0 ms on the reference machine), but not which file the load spends its time on. slice/avatar's doll-load handed the motions file's parse time to B-PYQWHCN7EXOY4HQR, which was dropped once the GPU's wake left the first-frame budget, and the note went with it.

## Notes
perf. Low stakes while content's marks together are about 25 ms of the 0.5 s first-frame budget (D-CBCY4M2MH23FPM7A); worth taking when the load grows, or when a content change wants its cost shown. Attribute the load by file, the doll's motions file first, as figures beside the launch marks, not a budget of their own.
