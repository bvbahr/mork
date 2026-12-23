---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - The near horde's day, night and lit runs are in the judged set, each held to its limits, and a full measured run on the reference machine passes them
  - The crowd gates fail on a client that submits fewer actors than the framing shows, the lit actors included, for each framing
---

# task/near-horde-judged

## Purpose
A change that breaks the frame of a horde night, or that culls zombies it should draw, fails a measured run and is not found by eye.

## Scope
In: the judged set, its limits and its pin, and what the crowd gates count.
Out: the limits themselves, which are the owner's, and the renderer.

## Context & constraints
The owner asked for the runs to be judged (2026-12-22, sheet near-horde: keep-checking = yes). Support work: it guards milestone horde, and takes the one support slot.

### Origin
Promoted from backlog: B-Q4WPVU2GCGCPLJWZ The near horde's runs join the judged set, day and night, and the lit one once it holds

### Why
The owner asked for it (2026-12-22, sheet near-horde: keep-checking = yes). Today these runs are made by hand and the harness reports the actors' share there without judging it, so a change can break the frame of a horde night unseen.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
crowd-d256-near, crowd-d256-night-near, and crowd-d256-night-near-lit when task/lit-draw has merged and it holds 4 ms. Do all three in one change after lit-draw, with a fresh pin.
- lit-draw holds it at 3.77 of 4 ms (c7179537), so all three can go in now. With them, review 79's finding 1 (medium): the crowd gates count the actors before the renderer culls, so a wrong cull makes the frame cheaper and still passes. Give the submitted count its own check for each framing, the lit actors included; the framing puts some behind the eye on purpose, so never ask for all 256.


## Next
Merged, run and pinned; closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 13ab8f28 (4dc360d5, 92fbec42, 13ab8f28), software rendering on gpc21: check, analysis, the suite (126 s) and the harness's tests pass. The client reports, for each frame of the window, how many actors with their feet on the picture it did not submit, and how many of the nearest band that a beam lights, wherever their feet are; the gates want 0 of both, and a framed run at least the framing's front share past the nearest band (101 by day, 100 by night). Four gated runs pass: near 202 submitted, night-near 201, lit 201, told 128, none left out. With the cull narrowed the lit run submits 174 to 185, over the floor, and fails on 16 to 27 left out. The three near runs are parts of the scenarios with the limits of D-CBCY4M2MH23FPM7A. In review; the reference machine's runs are owed.
- 9903d97b mends the review's two findings (a drawn range one short left the count at 0; a told count over part of the window passed); the verification says MERGE. check, analysis, the suite and the harness's tests pass. Reference machine, 9903d97b, gates passed in all four with none left out, gpu p99 of 14 ms / the actors' gpu share p99 of 4 / frame p99 of 8: near 8.45 / 2.94 / 4.48 ms; night-near 11.35 / 2.79 / 4.67; lit 11.13 / 3.55 / 5.50; told 128 5.95 / 0.63 / 3.46. Single runs are gated on what they drew and not judged by the budgets: the lit run's dearest actors-pump took 3010 us, where a system's limit is 3000. The full scenarios run judges them.
- The full scenarios run on the reference machine, 9903d97b (20261223T120829Z-scenarios): the three near parts are judged and within every limit. Worst of the three: gpu p99 11263 us of 14000, frame p99 5439 of 8000, a system's dearest 2561 of 3000, the actors' gpu share 3738 of 4000 (lit). The run as a whole fails on one budget that is not of this change: hunt128.tick.cpu.p99 8703 us of 8000 (B-IZCKTFB64LTVZQRD; no server code is touched here). So the runs pass and the pin, which needs a run within every budget, is owed.
- Merged as 499d9e39 (merge 2 of 3 since 91db3d58; branch CI 51361817507 and main's CI 51365960383 green). Both criteria hold; the pin is owed.

- The counted suite run that review 85 asked for: 423e2718 on deb15, performance, quiet (others 0.0 % of the CPU), exit 0, 136 s. The C cases of this change and of task/view-settings are in unit linux, 1 s, and unit asan, 3 s, 16746 checks each. The time is not judged: its limit is the owner's to set (sheet suite-limit).
- The full scenarios run on the reference machine, performance governor, 0c663aeb (the tree of main's 4409c3e6; 20261223T191428Z-scenarios): exit 0, every budget holds. The near parts' worst: gpu p99 11310 us of 14000, the actors' gpu share 3776 of 4000 (lit), frame p99 1839 of 8000. hunt128.tick.cpu.p99 is 2463 us of 8000. Pinned as the anchor, the first on performance.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
