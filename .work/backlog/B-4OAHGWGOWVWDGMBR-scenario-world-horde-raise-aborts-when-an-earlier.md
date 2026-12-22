---
created: 2026-12-18
---

# B-4OAHGWGOWVWDGMBR scenario-world horde raise aborts when an earlier hunter stalls

## Why
On rob1, scenario-world's horde raise aborts in some runs: "only 124–126 of 128 hunters found ground within 16 m of the crowd" (server/tests/support/world.rs `raise_horde`). Main does it too: 1 of 9 diagnostic runs, against 3 of 10 on agent2b-flow, a difference too small to read anything into. gpc21 has not shown it. An aborted run measures nothing, so a gate that needs scenario-world is held up by chance.

The cause, as diagnosed for flow 4b:
- In the concentrated layout, `place_hunter` takes a hunter as unfit when the server's global `mobs_stalled` moves within REACH_TICKS of its spawn, whichever mob stalled.
- A hunter accepted earlier, high in the 16 m vertical reach (dy 13–16 m, east side, chunk [2,-2,0] in all three cases seen), later stalls on every tick. It stands still, with no target, and the stall is `step_mob`'s residency check.
- From then on every later place is rejected, until the ~2048 places run out.
- Why residency lapses around that hunter was not found.

The diagnostic logs are at gpc21:/scratch/agent2/mork/agent2b-flow/diag/ (rob1.rep*.log for the branch, rob1.mrep*.log for main).

The fixes considered:
- Keep the layout's vertical reach inside what stays resident.
- Judge the new hunter against the stall baseline measured with no spawn.
- Respawn a hunter that stalls, which needs a per-mob stall readout from the server.

Why residency lapses decides which of these is right, and whether the lapse is itself a server bug.

## Done-when
- The raise cannot abort because a hunter placed earlier stalls.
- Why residency lapses there is known, and either fixed or named as the reason the layout keeps hunters inside it.
- A batch of rob1 runs of scenario-world raises in full every time.

## Notes
A second reading, from ladder's aborts (2026-12-18, mork-2-c; reviewed by astra):
- A hunter is accepted 2 chunks above the crowd, where its own step neighbourhood lies outside every player's reach: a player at chunk y=-4 wants [-6,-2], a hunter at y=-2 needs [-3,-1]. It steps only while chunks left over in the cache last, and stalls once they are replaced. Astra confirmed the arithmetic, and that main has as many such placements as ladder; the eviction itself was not caught in a failing run.
- That stall was the rule for every actor's step working as it was then decided, not a server bug.
- Fix the harness first, not the server: draw concentrated and reached candidates from the guaranteed step neighbourhood (`sim_reach_chunks()` less `STEP_REACH_CHUNKS`) on all three axes, from the actual player chunks, since the crowd's midpoint moves up to 22 m in the raise. If earlier hunters can still lapse as players move, count stalls per mob, and keep R128's zero-stall hold.
- Making `holds_around` ask for wanted chunks only would freeze a mob 8 m off across a chunk boundary and add a scan to the hot step path: a gameplay decision for the owner, not a scenario repair.
- To close the cause, capture one failing run with the evicted chunk, its tick, the residency centres and the accepted hunter.
Evidence: gpc21:/scratch/agent2/mork/ladder/horde-diag/ (logs, diag.patch, stale.py, review.md).
- Seen on the build host too (2026-12-22, a loaded one): 69 of 128 hunters on one run of the world scenario at ee4073af, in full on the next.
- The first two points of Done-when hold since tiers' step 6 (2026-12-22): a hunter is placed only where it is wanted and beside a player, and is judged by its own wait (D-7ZSMOGYIDFXYGOEJ). Two runs on the reference machine raised in full (20261222T063624Z, 20261222T074711Z). Drop this once ten of its runs in a row have.
