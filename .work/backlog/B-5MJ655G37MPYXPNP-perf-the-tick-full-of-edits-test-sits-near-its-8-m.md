---
created: 2026-12-08
---

# B-5MJ655G37MPYXPNP Perf: the p99 of a tick full of the desk's fresh-chunk edits is unmeasured

## Why
The desk's cap of 24 requests a tick (D-6SOY4R5SXJMLFWWL) was sized so a tick of edits that each generate a fresh chunk stays under the 8 ms tick p99, at 7.3 ms on rob1 then. a_tick_full_of_edits_to_fresh_chunks_holds_the_budget (server/tests/world.rs) has since read 2.5 to 8.1 ms over 40 ticks, and one run failed at 8.13 ms. A test that close to its bound flakes, and a real regression hides among the flakes.

## Notes
Today (2026-12-23): such a tick has a gate of its own, `world.desk_tick`, 13 ms at p95 and 22 edits a tick (the owner; D-6SOY4R5SXJMLFWWL), and read 10.6 to 11.0 ms on the reference machine. Spawns stay under `world.tick`'s 8 ms. What is open is only the tail: too few full ticks run for a p99. Everything below that names 8 ms, 24 edits or `world.tick` for edits is history.

Perf: the remaining gap is desk tick CPU p99, not the old flake. U-25AUAKLX5ZM3LGZ3 found the 24/23 fixture held: 4.680 ms estimated full tick, 4.914 and 4.964 ms spawn-shape means, p95 5.695 ms over 36 ticks. Measure enough full desk ticks for p99 alongside the prescribed mean-based estimate; neither means nor short-phase p95 establish the tail.

History. Merged from B-F6MSKIKCY23PY5YI and B-JSYFN2YQEJG2PN7A's desk-cap bullet.
- The cost is the desk's first edit of a chunk the sim does not hold, which generates it on the sim thread under the cap (rob1: p50 about 70 us, p99 about 280 us a chunk; builds copy from the sim-resident chunks, server/src/residency.rs). Generating it on the pool before the edit applies takes it off the tick.
- The 8.1 ms came from a loaded host. Owner, overarching-2 sheet (desk-cap = remeasure): re-measure on a quiet reference machine under the CPU tick clock (tick-clock = cpu, done: `busy_cpu`), then set the cap from that measurement (D-6SOY4R5SXJMLFWWL). A quiet reference machine is a measured run that waited for other load to fall under the limit (quiet-rob1 = wait-quiet). Re-measure when generation or the reference machine changes.
- task/tick-cpu (merged 2b8620b): the re-measure on a quiet rob1 reads 'tick busy [thread cpu]', the budget's clock, beside the wall.
- task/tick-paced (U-ADI4DBX237KTDC6O): a_tick_full_of_edits_to_fresh_chunks_holds_the_budget now fills a tick with the cap (`Desk::serve`), where its 2.5 to 8.1 ms were read over ticks the desk had split. rob1 at load 11 reads CPU p99 9.6 ms, mean 5.4 ms (debug limit 33 ms), 225 µs an edit, in line with D-6SOY4R5SXJMLFWWL's 190 µs, so a release `scripts/world.sh` on a loaded host may now fail it steadily rather than flake. The reference machine's measurement sets the cap, and it was measured and held: 24 fresh chunks a tick, tick busy [thread cpu] p50 4.35-4.42 ms, p99 4.86-4.88 ms, max 4.88 ms, mean 3.80 ms; wall p99 5.18-5.23 ms; 12 ticks, none missed; powersave governor.
- Overarching review 35: a_tick_full_of_edits_to_fresh_chunks_holds_the_budget went in slice/test-shape's step 5. Its figure is now `desk.full_tick.cpu`, the world scenario's desk phase (server/tests/world.rs, `desk`), which the measured run judges against `world.tick` (tools/harness/trials.json); the suite holds the tick only to its period, so the flake this item names is gone, and the cap's re-measure reads that figure.
- Deferred (2026-12-15 backlog cull): the open question is the fresh-chunk edit tick's CPU p99 against 8 ms, which today's reports give only as estimates and means (server/tests/world.rs); not started under the game-first direction until a game milestone's tick budget pulls it.
