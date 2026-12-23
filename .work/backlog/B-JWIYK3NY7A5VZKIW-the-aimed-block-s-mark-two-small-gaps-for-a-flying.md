---
created: 2026-12-23
---

# B-JWIYK3NY7A5VZKIW The aimed block's mark: two small gaps for a flying player and a scripted run

## Why
A player who flies through the ground can lose sight of the mark. With the eye exactly on the high side of a solid block nothing is drawn, and with the eye inside one the outline can lie outside the view, as no side is tinted there. A windowed scenario run also takes `--pitch` without `--eyes` when `--pace 1` is given, which it means to refuse.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Found by the verification of task/aim-highlight at c4ad29fc (shelf, briefs/aim-highlight-verify-result.md). Only flying reaches the first two. The places are `eye_within` in the client's block_mark.c and the scenario options in window_main.c. They exist on main once that task is merged.
