---
created: 2026-12-11
---

# B-FT756UI4Z2EMO6IA (perf) Cull terrain on the GPU with an indirect draw, if a farther view makes the seen pages too dear on the CPU

## Why
The sector cull (D-DHZVLWI4XB3733HL) still grows with the pages of the sectors the frustum may see, about two thirds of the page-by-page cull's CPU at the shipped view (terrain-cull p99 about 1.3 ms of the terrain step's 3 ms on the reference machine). A farther view distance grows that again. A compute pass that tests the pages, counts and scatters each ring nearest first, with an indirect draw, takes the cull off the CPU, at the cost of terrain's GPU share, the tightest budget, and of the runs drawn becoming a delayed read-back.

## Notes
- Take it only when a farther view distance, or more players in view, makes the seen pages too dear on the CPU; before it, the cheaper levers in D-DHZVLWI4XB3733HL's Consequences (each sector's pages as a contiguous range, then the chunk positions beside the chain).
- The pinned sokol has `sg_draw_indirect`, and terrain already needs compute (`terrain_supported`). The page-by-page oracle in client/src/terrain_cull_test.c could no longer check a GPU cull without a GPU, and CI's software renderer would run the pass on its CPU.
- From slice/terrain-cull (U-CK4FWCSFXCHETKT3), its design's choice C.
