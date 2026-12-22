---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - A near crowd run at night has the carried beam crossing the nearest band of the horde, and fails unless what was drawn shows that it did
  - The reference machine's figures for it are recorded beside those of crowd-d256-night-near, against the frame's limits, with a shot
  - The other crowd runs draw what they drew before
---

# task/lit-crowd

## Purpose
A horde night is played with the lamp on the horde, and that frame has never been measured: rung 6 cannot be judged on a picture where the beam falls beside the zombies.

## Scope
In: where the crowd bench's eye, seat or beam points at night, the check of what the beam lit, and the measured figures.
Out: making the lighting or the actors cheaper, whether the run joins the pinned set and what it is held to (the owner's, near-horde), the crowd's density, and how the lamp looks in play.

## Context & constraints
task/near-crowd (U-Q32KAFWT4D5LBW4X, merged 1643a26c) made the near runs; its night run took 11.5 ms of the GPU's 14 (p99) and 3.61 ms of the actors' 4, the beam falling beside the horde. A figure over a limit is a finding to report, not to hide by turning the beam.

### Origin
Promoted from backlog: B-KNKTYHN4BJ6HUQ3V perf: a near horde lit by the carried beam is unmeasured

### Why
The near crowd is measured at night (task/near-crowd, crowd-d256-night-near), but the carried beam falls on the ground beside it, so no actor close to the eye is lit by it. A horde night is played with the lamp on the horde.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
perf. Before rung 6 judges its frame. Seen in the shots of the reference machine, drive-calls/2026-12-22-near-horde of the shelf. The night near run took 11.5 ms of the GPU limit of 14 (p99) and 3.61 of the actors 4 as it is. Aim the seat or the eye so that the beam crosses the nearest band, and check from what was drawn that it does.


## Next
Find why the beam misses the horde, aim it, check it, measure it on the reference machine.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
