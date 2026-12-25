---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - The work and the memory of any square of the map, for any seed and any content that loads, have a complete written bound, and a test counts that no square passes it
  - On the reference machine the worst square that can be built is worked out within the time the pace gives it, beside normal chunk generation; the pace and the wait are set from that
  - The same seed and content give the same square on every platform, in debug and release, out to the world's end, whichever square is asked for first, checked by hash
  - Countries, places, roads, tunnels and lone buildings follow content's keys, and content outside the ranges the bounds need is refused at load by name
  - Every tunnel's cover and floor hold on the final ground, against every link near by, and no road shapes a place that is not its own
---

# task/map-squares

## Purpose
The world's map, worked out from its seed: which country a place lies in, where places are, and the roads and tunnels between them. The rest of the generator waits for it, and its cost decides how long a player who joins waits for ground.

## Scope
In:
- a square of the map as a function of the seed, the content and the square's numbers: countries, places, links, roads, tunnels and lone buildings
- the depth of the natural ground at a node, from a square's list, since a tunnel's cover and floor are judged on it
- content's keys for all of that, and what is refused at load
- a complete bound of a square's work and memory, and the choices that make the worst square smaller
Out:
- chunks made from it, and anything drawn, walked or lit: slice/faceted-ground
- the sim's table of squares, who asks for them, and joining (slice/faceted-ground, DESIGN-map.md, "When a square is not ready"). What the pace has to be is settled here, and what to do about it there.
- streets in towns, bridges, and hollows other than tunnels

## Context & constraints
- The owner asked on 2026-12-24, in session, to drive "the map stuff in addition to the general looks". The slice's plan had nothing start before a body can move on facets. This part does not depend on how a body moves.
- DESIGN-map.md of slice/faceted-ground is what is built. Its rules came from the owner's answers (sheet map-design) and from a sketch, which is kept on proto/map-layout and never merged. The sketch says the rules most exactly, but it checks no content, picks kinds by their position, and overflowed far out in its first form.
- What is most likely wrong: the earlier `~48 ms` med / `~62 ms` max local scaling estimate was a reckoning that the reference machine did not bear out (`123.7 ms` med / `144.3 ms` max on the first `rob1` run of the hand-built batch, which priced impossible geometry); whether a worst square fits `66.67 ms` on one worker (the plan) or needs two workers (`133.33 ms`, the reserve) is only known once the revised real-squares batch runs on quiet `rob1`. It is a measurement of a made worst case and not a mathematical guarantee.
- Bit-exact on every platform (D-276Z5EFVMZJ73CIW), nothing allocated after start (D-PSG42SGCEEZ762OS), and no game's word in the core (D-3POLEMZNRYHNLS6C).
- It stays on a branch of its own until the slice lands, after the first version of bashing. Main's own generator is not touched.
- The test suite's room on main is nearly used up, so the tests' time is counted from the start.

## Next
The design for the owner's 2026-12-24 map-walk changes and all twelve design-review findings is finalized in `DESIGN.md`, `PROOFS.md`, and `PLAN.md` (gentle bends keeping `STAGE = 64` round-nearest plus `80..150 ‰` chord-grade yield so bends lose `0` main roads; wider spacing and `600 v / 2 bores` checked with exact core predicates on fresh seeds `77–82` after retiring `71–76`; worst-square bound brought down in staged steps `135 800 → 112 400 → 112 500 → 108 400` lands with all certificates archived under `/opt/coding/share/mork/map-squares/bends/`; plants' `PLOT_MARGIN = 12`, whole-metre floors, and `LoneSelector` single-list handoff; Step 4 measured by one `160`-run assembled maximum-work batch and a real-queue pace bench on `rob1`).

**The check of the twelve fixes did not close** (`/opt/coding/share/mork/map-squares/bends/fixes-check.md`): caps and prices were argued on copies of the generator. `PLAN.md`, "Cut anew on 2026-12-25", moves each open point into the step that builds it, as a test over the generator's own code.

Steps 0 and 0b are built (main merged with named-field checks on all map content structs and unchanged pinned hashes; every loop counted zero-cost in `Counts` and audited in `PROOFS.md` §1; `map_squares::worst_batch` built over the generator's own functions for both Today's and Step 3's target tables).

**The worst batch, as built, gives no verdict.** At step 3's counts it takes 144 ms at its slowest on the reference machine, of 66.67. The review (`/opt/coding/share/mork/map-squares/early-batch/review.md`) found that its two dearest phases, 84 of the 124 ms in the median, price roads and plots that no square can have. The counting and the merge stand. The costliest real square found takes 24.

Next: the one round of fixes to the worst batch (`/opt/coding/share/mork/briefs/looks-map-squares-early-batch-fixes.md`) is built on `task/map-squares`: every input comes from real squares of lawful validated maps (`STEP_3` and `STEP_3_SIMPLE`, within `+10 %` of target lands, with isolated Option C make-ups on distinct captured real arguments, separate phase/make-up CPU profiles, overlapping chunk attribution with a chunk-only control, and both `W = 1` vs `66.67 ms` plan and `W = 2` vs `133.33 ms` reserve in the bench). Next are the check of these fixes and the reference-machine run (`mise run deploy U-PZS647AMJC2QUWZG world --ignored --exact map_squares::worst_batch`). Nothing of steps 1a to 4 is built before that. To the owner with their figures: the second worker, if one is not enough, and what wider spacing costs in main roads (59 to 61 broken of 576 on seeds 5 to 22). The owner does not accept a square that comes late, so that is no way out. The branch lands with the slice, after the first version of bashing.

## Evidence
- Bound: written in DESIGN.md, 251 000 lands, 19 800 bytes a list and 61 494 of scratch at most, every other kind of work capped beside them. The core's tests prove the partners, the 44 pairs that can shape a square and what a square's map asks for; and a test holds each row under its cap.
- Countries, places and links (`core/src/world/map/`): over 1000 places of each of seeds 5, 6 and 7, place, height, size and links equal the sketch's with content's odds and the link's own order.
- Same everywhere: hashes of the map near the start and at the world's end are pinned, and the Windows job runs them.
- Roads, main roads and ground: over 2873 links of seeds 1 to 3, way, heights, kind and main road equal the sketch's with tunnels off, as do the roads each square holds, and 10 800 nodes beside them equal its ground.
- Work seen with deadvox's content, over 13 448 squares of seeds 1 to 8, against the cap: places drawn 398 of 621, origins 232 of 388, windows 12 of 22, centres 12 of 43, lands on lanes 5499 of 42 300, under roads 4728 of 35 475, third places 43 613 of 148 992, search steps 56 816 of 549 900, main road work 32 132 of 84 304, heights held 3760 of 141 900, places settled 47 of 77. With tunnels: lands over walls 696 of 23 650 and under covers 5998 of 115 000, nodes shaped 5998 of 134 000 and looked at 6861 of 162 500, links looked through 24 814 of 1 655 500, link tests 19 756 of 1 111 550, reserve tests 5103 of 496 650, bores in a list 5. A list was then 9480 bytes and the builder 52 904; 493 of the squares hold a tunnel.
- Step 4 is reviewed, its fixes checked, and closed.
- Lone buildings: over seeds 1 to 3, 324 squares each, all 16 867 equal those of a copy of the sketch with the generator's draws and its level ground in 256ths. 63 plots differed until the copy also drew a place's size as content's odds say, steepened a place's bank past 176 m and blended level parts that overlap, which are all rules of DESIGN.md. 16.3 to 17.0 stand on a km² outside places, and no ground before a door lies more than 0.25 m off its floor.
- A list is 12 560 bytes, a lone building 12, the builder 52 912.
- The costliest square found takes 32 802 lands, and no row comes nearer its cap than places, 396 of 621. The 32 named squares are in the core's `costliest`.
- On the reference machine (rob1, 2026-12-24, release, other processes 0.0 % of the CPU; `step6-bench-1.txt` and `step6-pool.txt` in the share's `mork/map-squares/`): the first run of the bench, at c4bf426b, holds P = 2 with the slowest alone at 23.89 ms of 66.7 and none late, and every slower pace holds. The pool, 2849 squares of 68 contents, at 03de7256: the slowest takes 23.59 ms of CPU and the 32nd 20.14, and 18 of those 32 were not named. The bench over those 32, at 40972476 (`step6-bench-2.txt`, other processes 0.3 %): P = 2 holds, the slowest alone 24.12 ms and none late. `mise run deploy U-PZS647AMJC2QUWZG world --ignored --exact map_squares::bench` runs it again.
- Step 6 is reviewed (`step6-review.md` beside those files): the pace holds as a measured target, with no change to the code.
- A lone building's rule over a tunnel changes none of the 16 867.
- The nearest point says at most 0.08 voxels too far up to 127 voxels off, on 395 roads of maps and 798 made ones that a way may take (DESIGN.md, "Lone buildings").
- A difference of 17/256 from the sketch at a spot between nodes comes from the sketch cutting towards nought at negative coordinates where the generator rounds down, and the nodes agree.
- Step 3 is reviewed, its fixes checked, and closed.
- Tunnels: over 2014 links of seeds 5 to 7 and 11 088 nodes beside bores, way, heights, kind, bores and depth equal the sketch's with all rules but for four links. Two have a mouth where a town's reserve, 160 m at most, is nearer than the sketch's 192 m, one has a tunnel 4 m longer because the sketch tests whole voxels, and in one the sketch carries a tunnel one test farther, since its shorter try grows on after it is long enough. Of 576 main roads of seeds 101 to 118 the generator breaks 50 and the sketch without the new rules 53, none of them one the sketch keeps.
- Rules: with all of them 154 of 1536 main roads break, for 150 without, in the sketch. Both ends of every link agree on grids of equal lengths, in the generator's own selection.
- Step 0 (main merged): `origin/main` merged into `task/map-squares` with `worldgen.rs` and `worldgen/validate.rs` settled preserving both sides; every map content struct refuses list form (`every_struct_of_the_map_is_refused_as_a_list`); content rebuilt via `scripts/content.sh`; pinned hashes (`0x92df_a7d8_9404_1db7`, `0x2adf_fafb_c710_6dae`, `0x4ebe_2ad1_48a6_7839`) and `CASES[..3]` rows are unchanged.
- Step 0b (loop counts): `Builder::build` down to `country`/`noise` audited in `PROOFS.md` §1 (24 rows); every seed- or content-dependent loop counted in `Counts` (56 fields, `plots` and `lone_node_lands` split with `lone_lands = plots + lone_node_lands`) via `const COUNT: bool` (compiled out in normal builds); `a_square_s_work_stays_under_its_caps` proves `build` and `build_uncounted` return identical `List`s with zero allocations and all caps hold (`Builder + 324 <= 61 494`).
- Step 0b (real-squares worst-batch fixes): rebuilt `core/src/world/map/worst_batch.rs` and `server/tests/world/map_squares.rs::worst_batch` around real squares of 6 lawful validated 8-country `blend = 1024` + active `start`-fade maps (zero hand-built or moved geometry), dropping Today's table and halving, covering `STEP_3` (`108 265` target lands, `114 777` whole) and `STEP_3_SIMPLE` (`111 921` target lands, `119 208` whole, both within `+10 %`), padding lone lists to 12 real roads with neutral adjacent-square roads, making up `third_places`, `window_scans`, `centre_scans`, `mouth_checks`, and `STEP_3_SIMPLE` `link_tests` via isolated Option C inner-function calls on distinct real arguments consumed through `black_box`, profiling all 5 phases and 5 make-ups separately, attributing overlapping chunk ticks against a matched chunk-only control, and timing both `W = 1` (`66.67 ms` plan) and `W = 2` (`133.33 ms` reserve). Also made `every_struct_of_the_map_is_refused_as_a_list` exhaustively destructure all map content structs, and recorded `0` cap violations across `15 616` real-square runs in `PROOFS.md` §1. Reference-machine run pending (build-host times say nothing and are not recorded).
- The worst batch on the reference machine (rob1, 2026-12-25, release, at 93d34852c, other processes 0.3 % of the CPU; `early-batch/rob1.txt` in the share's `mork/map-squares/`): step 3's table takes 123.69 ms in the median, 126.01 at p99 and 144.33 at its slowest of 160 cold runs, today's 420.95 at its slowest, and no chunk came late. A land costs 405 ns there. The dearest of step 3: the ground of the lone buildings 42.7 ms, the tunnels' covers 41.0, way lands 8.2, the tunnels' look for links 7.8, cut lands 6.8. Half the lone ground saves 21.4 ms, half the covers 20.0, and no other half more than 3.9. `mise run deploy U-PZS647AMJC2QUWZG world --ignored --exact map_squares::worst_batch` runs it again.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a square's work is held by an octagon round each link, ties in an order that ends, 12 links / 300 m / 2 bores, and why no shared store of roads or per-square work cap
- [ ] decision: a tunnel's rock is asked for as a whole layer of cells, which is proven at the nodes, and not as a thickness
- [ ] learning: on a grid without an edge, breaking ties by plain numbers can leave places apart, since a chain of earlier links need not end
- [ ] learning: the count of the dearest kind of work does not rank runs by time; to find the slowest inputs, time all that a search kept
- [ ] backlog: for slice/faceted-ground: the ground is held to a building's floor at five points only, so whoever builds the foundation fills each column down to its own ground
