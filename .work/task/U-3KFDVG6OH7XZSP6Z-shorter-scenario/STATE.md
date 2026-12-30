---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-30
success_criteria:
  - the log of a world run says where the time outside its measured phases goes
  - a whole run on the reference machine takes at most half of today's 1,350 s, and every phase is measured over as many ticks as before
  - no phase, check or judged figure is lost
---

# task/shorter-scenario

## Purpose
A run of the whole load scenario takes half an hour of the reference machine, and most of what isn't measuring in it is waiting. It gets shorter without losing a figure that is judged.

## Scope
In:
- what no measured window needs: raising and dismissing the hordes, opening eight players' views, flying players to their places
- a proposal, with figures, which recorded but never judged phases may leave the run: the owner says
Out:
- the server: its desk takes one spawn a tick, and that is the floor
- windows, warm-ups, checks, limits and names of figures

## Context & constraints
The Notes below hold what is counted so far. Half of 1,350 s can't be met by set-up alone (2026-12-29); the rest is the owner's choice of phases.

### Origin
Promoted from backlog: B-JWRV62M66PCGHE6V A whole world scenario takes half the time

### Why
The owner, 2026-12-25, on a whole world scenario of about half an hour: "half an hour is way too long". The last whole run took 1,350 s. Much of that is not measuring: R256 alone took 487 s for 140 s of measured phases (gpc21:/scratch/agent1/mork-lead-1/alone/rob1-r256-9a95a114f.log), and P256 raises its horde for 151 s before its 100 s of measured phases (20261225T163004Z-scenario-world on the shelf). The desk takes one spawn a tick, which is 9 s for 256, so the rest of that time goes somewhere nobody has looked yet.

### Done-when
- the log of a world run says where the time outside its measured phases goes
- a whole run on the reference machine takes at most half of today's 1,350 s, and every phase is measured over as many ticks as before
- no phase, check or judged figure is lost

### Notes
- Until then a merge runs only the groups its change can move, by `MORK_WORLD_ALONE`, and the whole scenario runs once when a slice closes.
- The owner, 2026-12-25: "the visibility range (minimize meshing) would also help, maybe?" First thing to try. P256, R256, R128 and the besieged runs seat eight players at the client's full view (`Crowd::start_full_view`), in the server's own process, on four cores. They wait for the chunks to be held, not for meshes (`Pursuers::all_held`), yet every chunk is meshed all the same, and no figure of these groups is about a mesh. The full view itself has to stay where the download is judged: so players that hold the view and mesh nothing. Not measured: how much of P256's 151 s that is.
- The run of 2026-12-26 on main 318951ee5 took 1,520 s, 1,719 with its build and copying (gpc21:/scratch/agent1/mork-lead-1/alone/rob1-whole-318951ee5.log). Its phases print 1,186 s, some of them inside others: P256 275 with 144 for raising its horde, R256's spread 85 for 33 measured. The half asked for stays that of 1,350 s.
- Counted out of that log: 705 s are phases that measure, 206 named set-up, 31 inside P256 in none of its parts, 578 in no phase at all. Half of 1,350 s cannot be met while every phase keeps its ticks: 20,400 ticks of windows, bursts and warm-ups are 680 s at 30 a second. So first a step that only names all of the time (gpc21:/opt/coding/share/mork/briefs/world-scenario-half.md, reviewed), then the savings from its figures, and with them the owner's choice which phases that are recorded and never judged may leave the standard run.
- Named in full on 2026-12-29 (6770107f2, `20261229T124501Z-scenarios`): 1,487 s, of them 1,084 measuring and 400 set-up, 2.7 in neither. The largest set-up: flying P256's players 59 s, its hunt's first site 33, the floors of R256's players apart 27, L512's flight 18, and eight players opening their views some 15 s each time. Raising the hordes counts as measuring: 146 s in P256 with its set-up, 73 for R128 spread, 29 to 30 each for three of R256. So set-up alone can't bring the half; which recorded, never judged phases may leave is the owner's to say, once the new ground is on main.


## Next
The first step, hordes raised and dismissed in batches, is on the branch task/shorter-scenario: in review, and running whole on the reference machine (2026-12-30). Then it merges. After it: count in ticks what one opening of eight views waits for (some 15 s, seven times) and what the flights need (some 90 s), then the figures for the owner's choice of phases.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
