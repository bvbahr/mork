---
phase: finalize
parent: U-CK4FWCSFXCHETKT3
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - Three judged runs at 840e3908 and three at its first parent, none void, logs kept, figures in Evidence against the slice's marks
  - The window scenarios' shots at both commits side by side through dert, with runs drawn per viewpoint
  - The slice's perf Harvest line written, and B-5BSNA24YH4RO4SWN noted with the terrain-pages figure
---

# task/cull-judged

## Purpose
Judge slice/terrain-cull's sector cull on the reference machine: three frame-unsynced runs at task/sector-cull's merge 840e3908 interleaved with three at its first parent, plus the window scenarios' shots side by side (PLAN.md task 2).

## Scope
In: the six interleaved `frame-unsynced` runs on the reference machine (the slice's DESIGN, How the three judged runs are taken), their viewpoint shots side by side with the runs drawn at each, the Evidence table against the slice's marks, the slice's `perf:` Harvest line, and the terrain-pages figure for B-5BSNA24YH4RO4SWN.
Out: DESIGN's Risk levers (planned only if a run misses a mark); main's daily `scenarios` run after the merge (the slice's finalize cites it).

## Context & constraints
- Both commits are deployed from detached worktrees of their own, so each bundle's provenance names its commit and nothing is committed in a checkout while it deploys (L-7AXGZLQWRJYLKZRV).
- Each run's logs are copied out before the next (L-F6CYOPBOJF6EGS23); a void run (exit 3) is kept aside and run again (D-V5L3RY3OGNJDL3DT).
- The viewpoint shots are the `frame-unsynced` runs' own (`frames_shoot`, the viewpoints of `content/local/view.libsonnet`), with the runs drawn the client prints at each.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Every mark is met and the shots match; next the lead's merge, then finalize. No question waits on the owner, though the shots page is there to look at.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Runs: six `mise run deploy U-CK4FWCSFXCHETKT3 frame-unsynced` on the reference machine, base (1b5fd1c1, 840e3908's first parent) and slice (840e3908) in turn, each from a detached worktree at its commit so the bundle's provenance names it. All six exited 0 at the first try, none void: the lock held exclusively, powersave, compositor off, the others 0.8 to 1.4 % of the CPU. Each run's console and logs were copied out before the next, into the unit's scratch folder on the build host (`<commit>-<n>`).
- Figures, µs, thread CPU but the GPU's (bucket bounds where the histogram gives them):

  | run, in order | terrain-upload p50 / p99 / max | terrain-cull p50 / p99 / max | terrain-pages p50 / p99 / max | frame p50 / p99 / mean | gpu-terrain p99 / mean | gpu p99 | others |
  |---|---|---|---|---|---|---|---|
  | base 1 | 396..399 / 2,080..2,111 / 3,199 | 376..379 / 2,048..2,079 / 2,571 | 10 / 49 / 621 | 736..743 / 2,976..3,007 / 1,145 | 4,096..4,143 / 3,323 | 6,016..6,079 | 0.9 % |
  | slice 1 | 260..263 / 1,376..1,391 / 1,995 | 236..237 / 1,328..1,343 / 1,922 | 15 / 63 / 585 | 592..599 / 2,560..2,591 / 990 | 4,096..4,159 / 3,306 | 6,016..6,079 | 0.8 % |
  | base 2 | 400..403 / 1,936..1,951 / 2,188 | 384..387 / 1,904..1,919 / 2,140 | 9 / 45 / 134 | 736..743 / 2,976..3,007 / 1,161 | 4,096..4,159 / 3,301 | 6,016..6,079 | 0.9 % |
  | slice 2 | 256..259 / 1,360..1,375 / 1,922 | 234..235 / 1,296..1,311 / 1,854 | 16 / 70 / 118 | 584..591 / 2,272..2,303 / 972 | 4,096..4,159 / 3,312 | 6,016..6,079 | 0.9 % |
  | base 3 | 356..359 / 2,080..2,111 / 3,023 | 336..339 / 2,016..2,031 / 2,974 | 9 / 47 / 232 | 672..679 / 2,944..2,975 / 1,073 | 4,096..4,159 / 3,306 | 6,016..6,079 | 1.4 % |
  | slice 3 | 256..259 / 1,360..1,375 / 1,509 | 234..235 / 1,312..1,327 / 1,430 | 15 / 63 / 632 | 584..591 / 2,304..2,335 / 1,000 | 4,096..4,159 / 3,312 | 5,952..6,015 | 1.1 % |

- Against the slice's marks (criterion 2), every slice run meets each:
  - `terrain-upload` max under 3,000 and below the base's lowest, 2,188: 1,995, 1,922, 1,509. Two of the three base runs broke 3,000 (3,199, 3,023).
  - `terrain-cull` p99 below the base's lowest, 1,904..1,919: 1,328..1,343, 1,296..1,311, 1,312..1,327, about two thirds of the base's; its mean 387..401 against 537..592, its p50 234..237 against 336..387. The DESIGN's guide of about 0.9 ms p99 is not reached: the sector cull is about 65 to 70 % of the page-by-page one here, where the build host's benchmark gave 45 %.
  - `gpu-terrain` p99 at or below the base's highest bucket, 4,096..4,159: all three in it, means 3,306..3,312 within the base's 3,301..3,323, so no extra pair was needed.
  - frame p99 at or below the base's highest, 2,976..3,007: 2,560..2,591, 2,272..2,303, 2,304..2,335, the frame's mean down from 1,073..1,161 to 972..1,000.
- terrain-pages (B-5BSNA24YH4RO4SWN): copying `next_live` whole costs p99 63..70 µs on the reference machine against the base's flat live list's 45..49, p50 15..16 against 9..10; the max is up to about 600 on both sides. That is under the DESIGN's 160 and far from the build host's software 336, so the copy holds as it is.
- Shots (criterion 3's part 4): the four viewpoints of `content/local/view.libsonnet` from all six runs, side by side with the runs drawn at each, on the shelf in `U-7GX2YB3WF5RSG6WP/shots.md`. Far and horizon draw the same runs in all six (10,734 and 8,034). Near (9,414..9,540 base, 9,449..9,555 slice) and cave (9,126..9,890 base, 9,158..9,542 slice) move between the base runs themselves, as the world held at the shot is not fixed (L-VVX6UCWSC4IZLENN); the slice lies within the base's spread but near in slice 1, 15 runs above. Pixel counts on the PNGs: the frame-wide differences are faint (at most 16 levels in the cave) and part the base runs from each other as much as base from slice; base 3 and slice 3 match to 1 pixel in the cave and 12 at the horizon; the stronger differences sit where the walking actors stand and occur between base runs too. The same terrain is drawn.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf (in the closing commit): done, the six judged runs and the slice's perf line (on the slice); not done, nothing of this task's; gap, none of this task's
- [x] dropped by the lead: B-5BSNA24YH4RO4SWN measured on the reference machine, terrain-pages p99 63..70 µs (base 45..49), max about 600 on both sides; the whole copy holds under the DESIGN's 160, so the item can be dropped
- [x] folded into the slice's learning candidate (for the slice's harvest): its build-host learning candidate does not hold as worded on the reference machine: the sector cull took about 65 to 70 % of the page-by-page cull's time there (p99, mean and p50 alike), not 45 %

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 six frame-unsynced runs on the reference machine, base and slice in turn, none void; every mark met; the shots side by side on the shelf
- 2026-12-11 merged to main (records only); every mark met on the reference machine
- 2026-12-11 phase execute → finalize
