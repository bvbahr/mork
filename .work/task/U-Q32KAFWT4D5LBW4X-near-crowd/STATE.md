---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - A crowd bench framing puts a stated share of the crowd inside each distance of `world.actor_lod` and `world.actor_pose`, and its GPU share, frame and actors-pump are recorded on the reference machine beside the far framing's.
  - If a limit breaks there, the smallest cut that restores it is made and measured; if none does, nothing more is built.
---

# task/near-crowd

## Purpose
The frame a horde night is played in, with the horde close around the player, has measured figures before slice 8 judges it.

## Scope
In: a near framing of the crowd bench beside the far one, a check that it is what it says, and its figures on the reference machine.
Out: the far framing, any new gate or limit, and a cut unless a limit breaks.

## Context & constraints
The far framing's runs are the comparable baseline (D-SMS3YQGY5HXLLELU).

### Origin
Promoted from backlog: B-FIXMUF63EY5JVKMP perf: a horde closing in on the player is unmeasured on the client

### Why
The crowd bench stands every actor past 35 m, so its frame of 256 is drawn at the coarsest level with half the poses held. In play the horde ends up around the player, where every actor is posed each pump at a finer level. Forced to that work, the isolated pump at 256 has a p50 of about 2 ms of its 3 at the floor clock, and 4 pumps of 60,000 went over. The frame a horde night is played in has no figure.

### Done-when
- A crowd bench framing puts a stated share of the crowd inside each distance of `world.actor_lod` and `world.actor_pose`, and its GPU share, frame and actors-pump are recorded on the reference machine beside the far framing's.
- If a limit breaks there, the smallest cut that restores it is made and measured; if none does, nothing more is built.

### Notes
- Belongs before horde-night (slice 8 of milestone/horde) judges its frame. The far framing stays as it is: its runs are the comparable baseline (D-SMS3YQGY5HXLLELU).
- Candidate cuts, unmeasured, only if a limit breaks: a smaller `far_from_m`; a second, slower rate beyond 60 m; caching the slerp angles of a frame pair (about 7 % of a pump); culling actors off screen; packed vertices.
- The pump's rare spikes have an unknown cause: near ones run the usual instructions in up to 56 % more cycles. The cache-miss and TLB events (`test-support/src/perf.rs`) would tell a cache stall from a busy hyperthread or an interrupt.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
