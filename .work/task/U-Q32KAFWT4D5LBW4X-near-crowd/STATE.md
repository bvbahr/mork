---
phase: finalize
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
Nothing: delivered.

## Evidence
- Merged at 1643a26c: runs `crowd-d256-near` and `crowd-d256-night-near`. 50, 30 and 20 % of the crowd stand at 2 to 20, 20 to 35 and 35 to 50 m, 80 % of each in the 90 degrees before the eye. Each run fails unless every frame of its window drew all 256 actors, at the framing's levels (127, 78 and 51) and poses (230 to 231).
- Reference machine, 2026-12-22, three runs each on af4d1862 and one each on 47d187a3 under the stricter check, which gave the same. Milliseconds, near against far, day then night:

| Figure | Day | Night | Limit |
|---|---|---|---|
| Actors' GPU share | 3.67 / 1.28 | 3.61 / 1.31 | 4.0 |
| GPU p99 | 9.0 / 5.8 | 11.65 / 7.5 | 14 |
| Frame p99 | 4.2 / 3.0 | 4.3 / 3.2 | 8 |
| Largest system | 2.4 / 1.7 | 2.4 / 1.7 | 3 |
| Actors pump p99 | 2.08 | 2.11 | none |

- No limit breaks, so no cut was built.
- Review FIX FIRST 4, all four closed by the verification (briefs/near-crowd-* of the shelf). Overarching review 77 read the merge.
- The owner, 2026-12-22 (sheet near-horde): the framing as measured is the horde to hold, and the runs join the judged set (backlog).

## Harvest
- [x] decision: the two framings do not compare; the far one stays the baseline (D-SMS3YQGY5HXLLELU, amended)
- [x] backlog: a near horde lit by the carried beam; the terrain upload's p50 in the near view (both recorded)
- [x] backlog (taken up by task/lit-draw, which leaves out what is behind the eye): about 35 more actors in the nearest band would break the actors' 4 ms, by estimate; actors behind the eye are drawn, as the client culls none off screen, which is the first cut to try
