---
created: 2026-12-09
priority: '2'
---

# B-B2NZVGMGMPH5K5VA The measured window reports live pages and drawn runs apart

## Why
The view trial asks for the load actually drawn, but client/src/measure.c prints `pages_live`, taken from the live page table before terrain.c drops invisible chunks and picks drawable runs, so two views can report one page count while drawing different amounts of terrain.

## Notes
- Overarching review 10, finding 3. Label the existing count `live pages` and report the renderer's `runs drawn` (already counted for window_main.c's text); rename "pages drawn" in slice/limits DESIGN.md (the view trial and the table of what is recorded) to match.
