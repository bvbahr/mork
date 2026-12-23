---
created: 2026-12-23
---

# B-56DUG4CY5MCM63NZ Heap of the core's that lasts between sessions lies outside the block and its footprint

## Why
Review 78 found the view settings kept heap for the process's life, outside the memory the client declares. They no longer do, but other parts of the core still do between sessions, so the declared figure is short by them.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Named by task/settings-storage (U-655TFLZDERCOBIRL): the profiles folder's path (`Profiles`), the pins and the content cache.
- D-VJ4AJBXXRDPTBKNA and D-CBCY4M2MH23FPM7A say what is counted; what is found is either declared or moved into the block.
