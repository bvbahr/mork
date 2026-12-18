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
TODO
