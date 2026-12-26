---
phase: execute
parent: U-3UATDDE67HY2ODG7
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - A horde walks straight to a goal within roam_radius_m of its home at its kind's pace, rests there and draws the next, with players on or without, and stands still while the server is stopped
  - Its live zombies keep to it. On open ground none is farther from its place than join_radius_m while it travels, after a rest all of them mill about it, and a hunt comes first
  - The same seed and the same inputs give the same trips on the same ticks, also across a restart
  - With 64 hordes the pass stays within the 0.1 ms at the 99th percentile that it has while nobody is near, on the reference machine
  - The owner has met on a demo server a horde that stands, goes past them and is gone
awaiting: owner
awaiting_since: 2026-12-26
---

# task/horde-travel

## Purpose
Hordes that stand for ever make a land one can learn by heart, and a player who stays in one spot would gather zombies about them. Step 3 of the slice's plan lets hordes come, pass and go, with players on or without.

## Scope
In: the trips about a home and the rests; live zombies that keep to their horde's place; what the report says of it; `demo-hordes` changed so that the owner sees one come and go within minutes.

Out: goals at towns and farms (they come with the new map), anything that draws a horde (B-P4QVZO3FSG7XQSKZ), hordes that merge, and the measurement under full load (step 4).

## Context & constraints
- The slice's DESIGN.md decides: "How it moves", "The same every time".
- Built on task/horde-fold (d44069a83), which is not compiled yet; what its first build changes is merged in later.
- The save's format stays: a trip's goal and rest follow from the secret seed, the horde's number and the trip's.
- A live zombie walks 0.9 m/s with pauses, about 0.56 m/s over legs of 6 m, against the horde's 0.5. The margin is small, so the bounds on how far it may fall behind are written before the first run.

## Next
Hold: The owner sees a horde come, pass and be gone (shelf sheet drive-calls/2026-12-26-open-questions/open-questions.ask.json, question horde-comes-and-goes)

On main as 8b04dbba3 and served on :7777 since 2026-12-26 09:35. Waits for the owner's word on a horde that comes, passes and is gone (the last criterion); then harvest and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- At a8a6f266a (2552 tests, check, analysis): trips are straight, on schedule and about the home; an hour without players moves the hordes as an hour with one far off does; saved and restarted in mid-trip and in mid-rest they go on the same, and a stopped server's clock moves nobody. Each of the ten tests was seen to fail with its rule taken out.
- Live zombies on open ground, near and far tier, at the base game's numbers: at most 16.1 m behind on a 140 m trip (64 allowed), all within 7.2 m after the shortest rest (13.96 allowed). The same with a trip of 340 m before the test was shortened: 6.2 m after the rest.
- Reference machine, a8a6f266a, 64 hordes on the way and 504 live zombies looked at: 0.053 ms at the 99th percentile of 0.1 (0.039 before they travelled); no case over its limit, no allocation (deploy U-GDEXE25B2UO4OCDZ-travel, herd_unfold::bench).
- The gate of the merge, 2026-12-26, at a8a6f266a, main's code of 2a5f722e8 joined in: check 13 s, analysis 20 s, and the counted suite run 138 s of 158 on the measuring host.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
