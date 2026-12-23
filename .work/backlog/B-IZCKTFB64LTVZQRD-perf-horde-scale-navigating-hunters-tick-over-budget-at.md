---
created: 2026-12-17
---

# B-IZCKTFB64LTVZQRD perf: Horde scale: navigating hunters' tick over budget at 32 and 128, with first-route latency, route-less steering and residency stalls told apart

## Why
With navigating hunters, the world scenario's hunt32 and hunt128 tick CPU p99 stays over the 8 ms budget (18,175 and 23,039 us in slice/flow's fix-round run, against 13,951 and 15,871 at told's steering-only baseline), so the horde cannot yet be claimed playable at scale. Three things are unexplained and easy to confuse: the latency to a first route at scale (not measured: no first-route tick is reported), route-less steering (18 to 23 % of hunter-ticks steer without a route, a proxy that is not a latency), and residency stalls (`mobs.stalled`, mobs not stepped because their position lost residency, which vary run to run: hunt32 881 mob-ticks in the fix round's run and 0 in 1b's; hunt128 0, 2674 and 0 in the fix round's, the pricing and 1b's runs; and are not a navigation cost). Navigation's stage is about 490 ns a charged unit at hunt128 against about 120 ns in the graph-heavy one-hunter phase, so the unit weights may be off.

## Done-when
- The scenario's report splits the tick by stage per tick, gives a first-route tick figure per hunter at 32 and 128, and keeps `mob_stalled` apart from route-less hunter-ticks.
- Which positions lose residency is found, and the tick at hunt32 and hunt128 is either within budget on the reference machine or its remaining cost is attributed and handed to slice 5's scale gate (P256).

## Notes
- Filed from slice/flow's Harvest and kept by the post-tracer direction review (horde/direction-flow.md, 2026-12-17), finding 2; under the horde milestone's scale gate, slice 5 (tiers). Not a prerequisite of flow's 1d.
- Navigation stage p99 7 and 13 ms (hunt32, hunt128), maxima about 8.1 and 15.0 ms; figures in flow's STATE.md Evidence (runs `20261217T020035Z`, `20261217T032302Z`, `20261217T041713Z`).
- The budget (12000 units a tick) and the weights are the owner's to re-tune.
- flow finalize: the performance gaps of slice/flow remain here: time per unit and the budget's setting from content (the weights and 12000 are the owner's), a first-route tick figure, the stage split per tick. Done in flow: work counted in units, graph steps priced (GRAPH_UNIT), separation reads bounded at mobs x candidates, nav stage timed, graph and field work split in the report.
- From slice/told's close: the figures suggest that the paced players' world-light floods lead the concentrated tick, not the horde's count: a spread horde with standing players floods nothing and ticks at 1.7 ms against 18.9 ms concentrated, and 32 and 128 hunters tick alike. It is not proved, since standing against pacing changes more than the floods and most of the spread horde is not stepped. Attribute it before slice 5 designs tiers; if a pacing crowd is the harness's cost and no player's play, whose gate it is goes to the owner.
- From slice/ladder: with a shaft in every building (20261218T071131Z-scenario-world), the oldest route held at 128 hunters was 142 ticks old, against 12 to 30 on main before, and 6 routes were released, against 0. The tick did not move. Look at it with the first-route figure.
- The owner is to be asked, before slice/tiers' step 5, whether its hunts and the tick's gate may set the budget and GRAPH_UNIT (review 74; that slice's STATE.md, Next).
- The owner's pair (2026-12-22, zombie-routes): GRAPH_UNIT 16 and nav_work_per_tick 4,000, and 6,000 if slice/tiers' step 7 leaves room.
- 2026-12-23, 0c663aeb on the reference machine's performance governor (20261223T191428Z-scenarios): hunt128's tick p99 is 2463 us of 8000, against 8703 on 9903d97b at powersave. The governor, and the hunt's code merged between the two, are not told apart. The tick's half of the second outcome holds at 128; which positions lose residency, the split by stage and the first-route figure are still open.
