---
phase: initialize
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - With L512 (504 zombie_1 and 8 players at four sites), the measured world scenario on the reference machine holds the server's tick CPU p99 at most 8 ms; R128's concentrated tick, moved here from slice 1, holds the same bound; P256's pursuit holds it with its edit burst laying walls across the pursuers' routes, and the run shows route rebuilds
  - 'A mob beyond the players'' 16 m reach moves instead of freezing, and its promotion to the full tier passes the support and clearance checks against held blocks: a module test covers a top over a cave, a non-solid opaque top and a gap too low for zombie_1, and the scenario counts promotions moved or held back'
  - Tiers, staggering and the walkability graph's regions follow tick, id and position only and replay identically on the same build; regions are sized at freeze with a saturated fixture, allocate nothing in steady ticks and ship with their first consumer
  - With R256, concentrated and spread, the busiest of eight concurrent full-view clients holds 500 kbit/s
---

# slice/tiers

## Purpose
A horde the size the game needs lives on the server without slowing the tick: 512 live actors, 504 zombies and eight players, the zombies near a player at full care, the others cheaper, and none frozen because nobody stands close (horde PLAN.md, slice 5 and its workload table).

## Scope
In: where the server's tick goes with a horde near players, attributed first; the reduced tier and its promotion; staggered or cached perception; the graph's regions with their first consumer; the scale gates L512, P256 and R256, and R128's tick.
Out: abstract hordes and their catch-up (slice 6), predicting mobs (slice 7), bashing (survival-loop), what a client draws.

## Context & constraints
- The tick is over its 8 ms already with 32 hunters, and 128 cost about the same: what leads it is work done again for every player that moved, light, goal lookups and routes, and not the horde's count (DESIGN.md, Where the tick goes). So the plan cuts those first, and the tiers follow for the mobs that stand frozen.
- A step stays deterministic and the same for every actor (D-276Z5EFVMZJ73CIW, D-PEN2IMC2LDAPWBO2); pools are sized at freeze (D-PSG42SGCEEZ762OS).
- The sim's blocks and its column tops are held only for the chunks and columns within 16 m of players (`server/src/residency.rs#column_tops` gives none for a column that is not held). Beyond them the reduced tier reads the world itself, seed and edits, a column at a time, which holds nothing; what it reads there proves no body's width, so promotion checks it.
- Regions carried from flow have two open findings to resolve before they start (horde PLAN.md, section 5). No figure of this slice needs regions; whether they stay is asked of the owner.
- Raw CPU of two phases does not compare their work: the sim thread's clock moves by a factor of four with its load (DESIGN.md, How it was measured).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
An independent review of DESIGN.md and PLAN.md, then the owner's four answers. Steps 1 to 4 wait on none of them and can start after the review. The answers wanted:
- whether regions move out of this slice, which would change criterion 3's wording (recommended: they do);
- the route budget: `GRAPH_UNIT` 16 and `nav_work_per_tick` 4,000 (recommended), before step 5;
- the reduced tier's ground read from the world itself, where the milestone's PLAN.md says "on column-top candidates" (recommended), before step 7;
- 504 mobs all close to players, 9.2 ms, held as headroom and not as a gate (recommended), before step 9.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
None of the criteria is met yet; no product code is written. What the design rests on, all of it from prototypes that are not kept:
- Attribution and prices: reference-machine runs `953e0b80c1`, `96d7ed2892`, `d556b092a9`, `e1b1d40a6d` and `e95e7e8a2f`, each exit 0 with the machine otherwise idle. Figures and the outcome of every claim are in DESIGN.md, three of them disproved.
- Routes on fresh ground: counts by tick on the build host, a fresh server for each variant; no time was judged there.
- Exactness, by module tests of the prototypes: a field over columns built as it asks equals the field over whole graphs for ten goals, at 7 to 88 % of the units; a graph mended over 400 random edits equals the graph built whole, 204 of them changing it.
- Not measured: R256's downlink, and P256 with its burst at 4,000 units.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: two phases' CPU times do not compare on the reference machine, since a mostly idle thread runs at a quarter of its loaded clock; time a fixed spin beside them. It explains why 32 and 128 hunters both read 16 ms.
- [ ] learning: a graph step was priced four times over a field's unit, so a budget in units bounded no time; and graphs starve the routes wherever ground is new or edited, which shows as hunters that steer straight for 14 s.
- [ ] learning: a harness that asks the desk from one thread an edit takes 3 ms from the sim's tick without a single edit; judge a burst with few asking threads.
- [ ] learning: a phase that runs first leaves its graphs to the next, so a comparison of route budgets needs a fresh server for each variant.
- [ ] decision: light is flooded only as far as the seen threshold reaches (with step 2).
- [ ] decision: mobs look by the player's seat, every fourth tick; amends D-4OTYUR435IV4DNRU, whose table is keyed by actor (with step 4).
- [ ] decision: a graph is built by the column where a field asks, and a field stops at its followers (with steps 3 and 5).
- [ ] decision: the full tier is where a step's chunks are held, and the reduced tier reads the world itself; refines D-JVZKFAZKHJMQBQBJ (with steps 6 and 7).
- [ ] decision: a chunk's hash is a sum an edit carries along (with step 8).
- [ ] backlog: B-IZCKTFB64LTVZQRD and B-YHZKS4NJBEIHOW4T are answered by steps 1 to 5; drop them when those merge.
- [ ] backlog: regions and the build's region prepass with their two open findings, if the owner moves them out.
- [ ] perf: done, the tick attributed and every cut priced on the reference machine: R128 concentrated 16.2 to 17.1 ms raw p99 today and 5.8 with the prototypes, P256 with its burst 19.5 and 6.3, L512 16.8 and 5.9. Not done, any of it in the product. Gaps: R256's downlink and P256's burst at 4,000 units are unmeasured, and 504 mobs all close to players take 9.2 ms.
