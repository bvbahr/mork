---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - With L512 (504 zombie_1 and 8 players at four sites), the measured world scenario on the reference machine holds the server's tick CPU p99 at most 8 ms; R128's concentrated tick, moved here from slice 1, holds the same bound; P256's pursuit holds it with its edit burst laying walls in the hunters' way; at least 200 of the 256 hunt on average before, during and after the burst, the run says where every one of them stands, and some are stopped by the walls just laid
  - 'A mob beyond the players'' 16 m reach moves instead of freezing, and its promotion to the full tier passes the support and clearance checks against held blocks: a module test covers a top over a cave, a non-solid opaque top and a gap too low for zombie_1, and the scenario counts promotions moved or held back'
  - Tiers and staggering follow tick, id and position only and replay identically on the same build
  - With R256, concentrated and spread, the busiest of eight concurrent full-view clients holds 500 kbit/s
---

# slice/tiers

## Purpose
A horde the size the game needs lives on the server without slowing the tick: 512 live actors, 504 zombies and eight players, the zombies near a player at full care, the others cheaper, and none frozen because nobody stands close (horde PLAN.md, slice 5 and its workload table).

## Scope
In: where the server's tick goes with a horde near players, attributed first; the reduced tier and its promotion; staggered or cached perception; the horde's zombie walking straight, with no routes (D-4CAVBY52XNUR55NB; DESIGN-straight.md); the scale gates L512, P256 and R256, and R128's tick.
Out: abstract hordes and their catch-up (slice 6), predicting mobs (slice 7), bashing (slice/bashing, right after this one), the graph's regions and drops in routes (dropped with the routes they were for), what a client draws.

## Context & constraints
- The tick is over its 8 ms already with 32 hunters, and 128 cost about the same: what leads it is work done again for every player that moved, light, goal lookups and routes, and not the horde's count (DESIGN.md, Where the tick goes). So the plan cuts those first.
- The reduced tier is designed (DESIGN.md, 7; the shelf's drive-calls/2026-12-23-reduced-tier). Its 1 ms is in doubt until the reference machine runs L512 with it, in step 8c.
- A step stays deterministic and the same for every actor (D-276Z5EFVMZJ73CIW, D-PEN2IMC2LDAPWBO2); pools are sized at freeze (D-PSG42SGCEEZ762OS).
- The sim loads blocks and column tops only for the chunks and columns within 16 m of players. That says what is wanted and not what is held: wanted ground may not have come yet, and ground an earlier visitor left stays until its place is needed. So a read that succeeds never proves a player near, and a mob's tier may not follow from one (D-7ZSMOGYIDFXYGOEJ).
- The route finding stays in the code for a kind that asks for it in content, its tests keep running, and it costs nothing while no kind does (the owner, 2026-12-23, straight-zombies, route-code = keep-off).
- Until slice/bashing is in, any closed wall, a two-block ledge or a pit stops a zombie for good. The owner chose that order.
- Raw CPU of two phases does not compare their work: the sim thread's clock moves by a factor of four with its load (DESIGN.md, How it was measured).


## Next
agent2's session has ended and its branches are on the remotes; mork-lead-1 leads from here (the owner, 2026-12-23). In this order:
1. task/tiers-walk (270b4f78), 8c with 8d: far mobs walk, and no edge stops one. Main is merged in and CI is green (51434831173). The world scenario on the reference machine passes whole. Left: the owner's look at a far crowd (gpc21, :7777, from that commit), the merge.
2. task/spacing (11f0afab), then task/block-in-near-mob (304bcb9d), both reviewed, both with today's main and 1 merged in, and both waiting on 1.
3. task/tiers-gates (032fd51e), step 7, whose P256 takes 5311 of 8000 us on the reference machine. It holds task/edit-yield, so it waits on edit-burst's two limits, which are with the owner. Its verification left two points: a client whose datagrams a full outbox dropped counted as told, mended since (032fd51e), and a caller at the desk that outlives the sim, which is main's too and in the backlog.
4. DESIGN-straight.md's five steps, the first after 3 and the fourth after 1. The fourth, far hunters that slide, is built on 1 (task/far-slide, 9d089906) and in review; its cost for a crowd is read with the next world scenario.
Tick times are judged on the performance governor (hunt-gates, U-QXXWBQOAMUIVSB2O).

## Evidence
- Steps 3 and 3b are on main (f6035526; branch e791c6d7, CI 51217477999; main's CI 51220296258; the named suite 3 of 3).
- Step 3b (df20d56e; check passes, suite 1992 passed and 23 skipped): astra's three findings closed in its verification (MERGE). The 48-world hunts are no worse on all measures but two: cold not hunted +20.8 ± 10.6 against the looks' build, and routed not hunted +7.5 ± 9.9, which the bound of 15 leaves open.
- Why cold ground is hunted less (seeds 7, 29 and 14 traced): stopping fields is not the cause, since the older whole-field code at a budget of 60,000 gives the same rise (+20.82 ± 10.00), and the long way round is 14 % of it. A mob with a route stays on a cliff's top, since routes drop at most `drop_limit_m` (1.5 m), while the players of the hunt drop up to 48 to 59 m. A mob without a route walks straight at its player and off the edge, and stays near. Past about 21 m of height a hunter is out of the sim's reach and is not stepped, and it holds its target there. Not established: why each routed mob stopped, and why worlds differ so much.
<!-- Proof against success_criteria: test runs, commits, measurements. -->
None of the criteria is met yet. What the design rests on comes from prototypes that are not kept.

**Step 1, the goal's cell and the report** (task/tiers-goals): astra's code review asked for one fix round over five findings, and its verification closed all five. It found one more, medium, that the fixes had brought: a reader of the statistics could hold the sim's thread up. The lead narrowed that instead of a new round, by taking the lock out, and the report accepts that the kept ticks and the counted ones differ by up to two. The named suite passed 3 of 3, and the world scenario passed whole on a build host, with every tick kept at hunt32 and hunt128. The report's first reference run, before step 2 was in it, is 20261222T044508Z-scenario-world.

**Step 2, the short flood** (task/tiers-light): astra's code review said MERGE, with two lows. One, a test whose carried light never reached the body, is fixed and seen to fail without that light. The other stays: no test holds the line of `server/src/block.rs` that hands the reach to the sim, and losing it would cost time, not sight, which the hunt's budget shows. The named suite passed 3 of 3. On a build host, a throwaway bench of a body in the open at night, alternating runs: 182 to 64 us without a carried light, 189 to 70 with one, 2.8 times and not the prototype's 4.7.

On the reference machine it passes. The raw p99 hides a single cut behind the clock (`c.128.jump.light`: 15.8 ms raw against 16.7, 22.7 at the idle clock against 29.1), so light is weighed in a tick's fixed spins a flood (mean spins times ticks over floods), in hunt128. The bound was set before the run at half of what the prototype promised, 0.61 of the cost without it: at most 8.94. It takes 5.72 (48ed3df9, 20261222T054227Z-scenario-world), against 14.66 with step 1 alone (156f5776, 20261222T044508Z-scenario-world). Raw p99, before and after: hunt128 16.9 to 14.2 ms, hunt32 15.5 to 14.3; R128 concentrated is at 17.4 after. In hunt128's slowest ticks builds take 5.8 ms, light 3.2, sensing 3.0, stepping 1.6, goals 0.5 and telling 0.4.

**Section 3's design** (task/tiers-followers): astra's review found six gaps, three of them high, and its verification of the one fix round closed all six. It found one more, medium, in a worth check the lead had added: whether a hunter can be reached was read as a field is placed, not while it builds. Narrowed by its own remedy, that check is a hint and decides nothing.

**Today's hunts, by ticks alone** (387c5958 on task/tiers-floor, not merged; 16 worlds of 256 hunters and eight players, 1,000 ticks from spawning on ground no graph was built for): a hunter's first heading comes at tick 913 in the mean, 1,000 standing for never, and from 769 to 1,000 over the worlds; 702 ticks have neither a heading nor the player within reach. A world places four fields in all, 65 over the sixteen, and 40 of these have a follower out of their reach (134 of 221 over 48 worlds). Where all can be reached, the farthest one's cost is 0.12 of the field's largest at the median and 0.52 at the 90th percentile. It is B-4OPG7C7TW2V3CIVT's cold start, four sites at once: one hunter's box alone takes some 430 ticks to build. Counts are the same idle and under load.

**Sections 3 and 5 weighed again**, since step 3's own hunts sent it back: 61 % of the fields placed have a follower they cannot reach. astra's review asked for one fix round over eight findings, and its verification closed six. The two highs left were in rules the new design brought, so the lead split step 3 instead of a new round and moved them into its first half, where a review of the code judges them. Both are in the documents with their tests, and mended in the prototype before the figures were taken.

The hunts are ticks alone, 256 hunters and eight players a world for 1,000 ticks, cold and on ground routed beforehand, of 9b937fa0 on proto/tiers-routes. What each run would have disproved was written before it. Three groups of worlds: sixteen the design was made on, 31 the order of goals was chosen on (seeds 69 to 110), 26 nobody had chosen by (111 to 154), which now inform the pair, so step 5's gate takes seeds from 155 on.

| Figure | From |
|---|---|
| Served in time; worlds under nine in ten | the share a world, less two errors, over the 26, and over 57 with the 31 |
| Ticks without a heading, 249 and 180 at 16 and 4,000 | the 26, cold and routed; today's code there 700 cold |
| Builds in R128 and P256; the choice of a goal; a look | on the reference machine, 50e48fa0, exit 0; R128 is the worse of concentrated and hunt128. The mends since moved the units a world by 0.2 to 3.3 %, so it was not run again |
| What is left for builds, 4.5, 3.5 and 2.9 ms | 8 ms less the other stages of run `g` |
| 613 of 11,520 and 582 of 11,264 let down for over 150 ticks | each stopped field held against the whole one, over the sixteen and the fresh worlds: 186 of 4,096 and 427 of 7,424 at 4,000, 172 and 410 of 7,168 at 6,000. The longest was 892 ticks |
| 7 and 25 for 100 hunters | hunters with a way who came to a spell over 150 ticks, 812 and today's 3,077, over 12,288 |
| 16 to 27 % of the units on builds that find nobody | the 26, every pair, both grounds |
| Lasting pursuits 123 to 78; the worst two 254 and 228 to 312 and 301 | the 26, today's code and 16 and 4,000 |

Against today's code no pair is worse in any of the four measures. Step 3 alone, over whole fields, is open on routed ground in the ticks not hunted: 20 ± 19 more on the sixteen, 7.7 ± 7.5 with the 31, over the bound of 15 by 0.2. Its prototype lacks step 6, so its own hunts on main judge it. The order of goals was changed against the letter of a rule written before its runs (one measure of fourteen open, by 1.4 ticks): the older order fails the bound against today's code and the chosen one passes it, and on the fresh worlds the chosen one is no worse in any measure at any pair.

**The runs**, each exit 0 on the reference machine, otherwise idle. Phases are named by their run's letter: `a`, `b` are `953e0b80c1` (today's tick by stage), `c` is `96d7ed2892` (each cut alone), `d` is `d556b092a9` and `f` is `e1b1d40a6d` (the cuts together), `g` is `e95e7e8a2f` (graphs by the column, and the burst taken apart). The sixth, `50e48fa061`, timed each pair's builds.

**The conventions.** p99 is the 990th of 1,000 ticks ascending (`core/src/metrics.rs`), raw CPU; the idle clock is a value times 298 us over the mean of the tick's two spins; the slowest ticks are the 11 at or over the idle-clock p99. A phase has 1,000 ticks, but `b.p256.walled`, `c.p256.walled.all`, `d.p256.walled` and `f.p256.dug.most` 1,011 and `f.r128.run.most` 500. Stages were timed by the wall clock. It agrees with the CPU to the hundredth, to 7 % in the burst's phases, but reads 1.3 to 1.8 times it in the four phases of 1,011, where the harness's threads preempt the sim; no stage is cited from those.

**Sources of DESIGN.md's figures** beside its tables:

| Figure | From |
|---|---|
| 16 ms with 32 hunters or 128 | raw p99, 15.8 `c.32.jump`, 16.7 `a.128.jump` |
| Standing 4.8; one moving player 12.4 | raw p99, `a.128.stand`, `a.128.one` |
| Walking floods 77 % as often | mean floods a tick, 4.26 `a.128.walk` over 5.52 `a.128.jump` |
| Nine fields; 95 % of steps without a heading | fields finished; lost over asked, `g.p256.none` |
| The clock's factor of four | median spin 297 us `a.128.stand`, 139 `a.128.jump`; least 68, `b.p256.walled` |
| A lit player 1.45 and 0.31 ms | the three light columns over floods, `a.128.jump`, `g.r128.whole.u04` |
| Graph unit 106 ns, field unit 456 | builds over units, `a.128.jump`: 236 ticks all graphs, 705 with none |
| 4,000 units cost 2.6 to 2.9 ms | builds' own p99, `g.r128.whole.u04`, `g.p256.whole.u04` |
| Graphs eat 94 to 98 % | graph units over units, `d.p256`, `b.p256.jump` |
| Mended graphs 68 and 92 % | the same, `f.p256.most`, `f.p256.dug.most` |
| Looking every tick adds 2.5 ms | R128: 5.5 lit at 0.31 for 1.9, sensing at `a.128.jump`'s cost a mob for `g.r128.whole.u04`'s |
| The kept hash saves 43 us an edit | the store's part of an edit, 45.2 `f.p256.burst.all`, 2.2 `f.p256.burst.most` |
| 15.5, 12.8 and 14.3 m | derived: 16 m of held chunks less 0.35 + 3.0/30; less 1.8 + two steps of 0.6 + a tick's rise, 3.2 in whole voxels; less 50/30 |
| Seven ticks for the far row | derived: 25 chunks and 5 columns at 6 a tick, 2 ticks to arrive |

**Every claim committed before its run**, by what would have disproved it (`git log` of DESIGN.md holds the originals):

| Claim | Disproved by | Result | Outcome |
|---|---|---|---|
| *Before run 1.* World light leads | standing within 1 ms, or under 1 ms in the slowest ticks | 4.8 against 16.7 raw; 10.9 ms | holds |
| Goal lookups | no growth with pursuers, or under 1 ms at 126 | 31 a tick for 32 mobs, 115 for 128; 8.7 ms | holds |
| Builds | under 1 ms, or time that does not follow units | 6.0 ms; it follows them, at two prices | holds |
| Sensing beside the light | 504 times its cost a mob under 1 ms | 8.2 ms; 2.2 already at 128 | holds |
| Moving | the same | 2.8 ms | holds |
| Telling | under 1 ms with 120 mobs and eight clients | 0.56 ms, `d.r128.none` | **disproved** |
| Holding ground voids lights and goals | no more floods and lookups in ticks whose revision changed | 8.0 floods against 5.5, 117 lookups against 115, in 18 such ticks | holds for the light, hardly for the goals |
| The peaks fall together | one stage alone over budget, the others at or under their medians | light, goals and builds over their medians in all 11 | holds |
| The pacing is the harness's cost | walking floods more than half as often as jumping | 77 % | **disproved** |
| The clock moves | the spin within a tenth | a factor of four | holds |
| *Before run 3.* The cuts fit together at the idle clock | R128, P256 or L512 within 48 m over 8 ms there | 5.6, 7.1 and 5.8; with edits in every tick 14.6, all 4,000 units on graphs, no field finished (`d.p256.walled`) | **disproved** |
| A look every fourth tick lights a quarter | over two floods a tick with eight players | never over two in any staggered phase of runs 3 to 5, by seat, where today's tick beside them has up to eight; by id more can share a phase | holds as run |
| Goals are found again for a near change alone | over eight lookups a tick while edits go on | 5.9 on average, but up to 15, and over eight in 131 of 1,011 ticks (`d.p256.walled`) | **disproved** as a bound |
| The reduced tier is cheap with no table | over 1 ms for 480 mobs' turns | 0.09 ms a tick, 53 turns of 422 mobs, for centres alone; 480 were never run, and would be 0.86 at the same price | not shown for 480, and that move is not the design's |
| Fewer units still lead to the prey | routes on average over 2.5 m from the place wanted | 2.66 `d.504far`, 2.60 `d.254one`; 1.65 to 2.13 in the run's other pacing phases at 4,000 | **disproved** |
| *Before run 4.* A kept hash lets the desk's edits fit | 48 edits over 1 ms, or P256 with its burst over 8 at the idle clock | 1.1 ms (wall) in ticks of 40 or more; 12.2, and 14.8 without it | **disproved** |
| Mended graphs leave the budget to routes | graphs over half of the units, or no field in a second | 68 %, 92 % with an edit a tick; 123 and 38 fields finished | **disproved** |
| A field that stops makes 4,000 enough | R128: more steps without a route than at 12,000 | 66 % `f.r128.most.u04`, 77 % `f.r128.none` | holds, with builds that went on |
| *Before run 5.* The burst's slow ticks are the harness's | scripted edits still over 8 ms, or idle askers within 1 ms of none | 6.1 raw but 10.2 at the idle clock; askers 9.0 against 6.0 | undecided: threads cost 3 ms, and edits are not free |
| The chunk at hand saves a fifth | less than a fifth | 12 % | **disproved** |
| A build that looks for each follower once makes 3,000 units enough, over whole graphs | more steps without a route than at 12,000, in the pursuit or R128 | not run at 3,000, as the next claim replaced it before the run; at 4,000 in R128 69 % `g.r128.most.u04`, 77 at 12,000 `f.r128.none` | not judged |
| Graphs by the column at 3,000 units are enough | more steps without a route than at 12,000, in the pursuit or R128; or graphs over half | 55 against 95 %, 58 against 77; graphs 0 % of the units in the pursuit, 1.6 % in R128 | holds only on ground an earlier phase had built, with builds that went on |
| *After run 5.* The same on fresh ground | the first route, or half of the hunters with one, over a second later than today | counted on the build host, the counts not kept | answered by the hunts above: the first heading comes some 800 ticks sooner than today |

**By a module test of the prototypes**, whose log was not kept: a field over columns built as it asks equals the field over whole graphs. Step 5 proves it again in the product.

**Not known:** the burst, L512 and 504 close with the last cuts at 4,000 units; which stage leads a pursuit edited in every tick; the price of a reduced turn that clears a whole body; R256's downlink.
**Calm ground beside today's** (2026-12-22, look-study's `gentle()` switch, which lowers the relief and removes overhangs but keeps caves and buildings; step 1's code and step 3's, 92e60f42; 48 worlds each, a mean and twice its error, ticks of 1,000):

| With step 3 | Today's ground | Calm |
|---|---|---|
| Without a heading, cold and routed | 709 ± 11, 655 ± 19 | 678 ± 11, 621 ± 15 |
| Lasting pursuits, cold and routed | 150 ± 22, 147 ± 23 | 68 ± 9, 46 ± 8 |
| Not hunted, cold and routed | 20 ± 7, 36 ± 12 | 7 ± 4, 6 ± 4 |

Relief is much of the long spells and little of the rest: the first cold heading still comes at tick 901 of 1,000 (905), and graphs still take 98 % of the units. Step 3's one open measure closes on calm ground (+3.2 ± 3.7 against +10.0 ± 7.9), which is no judgement of it on the ground there is. The two grounds took different seeds.

**Step 6, a mob steps where its own step's ground is held** (task/tiers-held-step): astra's code review asked for one fix round over three findings, and its verification closed them and found nothing new. On the reference machine (6ef24704, 20261222T074711Z-scenario-world) the horde is raised in full, none waits for its ground or goes unwanted, and as many hunt as before: 31.39 of 32, 119.60 of 128 and 116.51 of 120, against 30.91 to 31.23, 119.97 to 123.72 and 113.41 to 116.10 in the runs before it. The same budgets break as on main. A first run (527351cd, 20261222T063624Z-scenario-world) had 109.98 of 128: the wider rule let the scenario place hunters two chunks above the players, past their 12 m sight, so a concentrated hunter now stands at most a chunk from some player's own.

**Step 4, a look every fourth tick** (task/tiers-looks, 61a20025 on main): reviewed by astra and verified, the named suite 3 of 3 with main merged in, CI 51091509909 green on the squash's own tree.
- The owner (sheet cliffs-and-words, 2026-12-22): merge-following = merge, so step 3b merges over its missed limit; cliff-behaviour = over-the-edge: a hunting zombie goes over the edge after its player, and takes a way round where that is short. It needs a design and its own measurements.
- Step 5's fix round (970bd41f, gpc21, the 32 gate seeds): served share cold 0.9498 ±0.0229, routed 0.9924 ±0.0031, each held to 0.9 less two errors. On 16 fixtures no hunt measure is worse than main's (no heading: cold −189 ±48, routed −410 ±60). A changed voxel marks exactly the columns that read it. check, analysis and the suite (2065) pass; tick time on the reference machine not yet measured.
- Verification of step 5's fix round: four of five closed. The fifth stood for a body whose box ends within a rounding of a voxel's side (radius 0.75099993 m; no shipped body): re-scoped to a margin of half the skin in the reach, with a test seen to fail without it. Builds that start over while chunks come and go are main's behaviour as well: B-NM43KH3SHO6H33ZS.
- Step 5 on the reference machine (970bd41f, one run; beside it three runs of desk-tick's d2d3d7ac or before, which has main's routes): hunt128.tick.cpu.p99 8.96 ms against 12.3 to 13.4, p95 8.19 against 10.8 to 11.6; hunt32 p99 4.7 against 5.6 to 10.6; r128.concentrated p99 6.7 against 9.3 to 9.9; run p99 8.06 against 11.3 to 11.6. The dearest navigation tick of hunt128 is 3.1 ms against 8.1 to 10.1. No missed tick. Over 8 ms are still hunt128's p95 and p99 and run's p99, by at most 1 ms, and the desk's two figures, which task/desk-tick mends.
- Step 4b's count (8484d212, gpc21, 48 worlds; every line the hunt printed before is unchanged): a hunter is stepped, grounded and over 1.5 m above its player in 3.44 ±0.49 % of all its ticks on cold ground and 3.39 ±0.50 on routed, 34 of 1,000. Of that time, cold and routed: a long way round 12.6 and 23.2 %, a route to an older place 25.5 and 27.9, a place on the top 22.2 and 21.6, something in the line 9.1 and 7.0, other 30.7 and 20.2, which steer straight at a place below and mostly walk, down hillsides too. Drops could serve at most about 31 and 47 % of it, by the coder's reading. Saw its player last on the top and heard nothing since: 17.8 ±4.0 and 18.3 ±4.2 %, not over the fifth that would take it to the owner, though the error reaches past it.
- Step 5 merged as 68d6945e (main's CI green, suite-named 3 of 3). A zombie that loses its player before it has a route reaches the place it remembers, within the doorway course's bound, where one going straight stalls (server/src/sim/doorway.rs), which is what B-4OPG7C7TW2V3CIVT asked for: dropped.
- Step 4b's experiment (proto/tiers-drops 92880ca6, never merged; gpc21, 48 worlds against 8484d212, whose lines it matches at 1.5 m): with drops to 7.5 m, cold ticks not hunted fall by 2.98 ±3.16 a hunter, 32.7 to 29.7, so by PLAN.md's rule it dies. Cold ground is no worse by step 3's rule; on routed ground time without a heading is +13.22 ±9.11, open. Served in time falls from 94.3 to 91.5 % cold and from 99.2 to 98.6 routed. Leaps mostly replace falls, 1.86 a hunter before and 1.84 after, since a mob without a route walks off a cliff anyway; cold columns built rise by 54 %. Of the 32.7 ticks, 27.5 are in spells that begin over 7.5 m above the nearest player, and in 19.3 the hunter was not stepped when the spell began. Fourteen older tests pin the old limit. On the shelf: drive-calls/2026-12-23-over-the-edge-2/result.md.
- Review of the count (task/tiers-edge 8484d212, shelf briefs/tiers-edge-review-result.md): OPEN 5, 2 high, 1 medium, 2 low. The totals on top stand; their split by cause does not yet: a route is called older by the goal wanted before the tick's senses, and a player last seen in the air past the lip counts as seen on the top, so the 17.8 and 18.3 % are too high by an unknown amount. The experiment's verdict rests on ticks not hunted and uses none of the split.

**Step 8, the reduced tier's design** (proto/tiers-reduced, f259a970, never merged): astra's review found twelve gaps, six of them high; its verification of the one fix round found eight, four high. The lead narrowed the design in place of a new round, taking out the worst case derived at load, the box of a turn's own reads and the promises about edges, and put the walk last. Reviews of the code judge those points, each named as a test in PLAN.md. The prototype's figures, all from gpc21: 6.9 spins at p99 of 7 allowed, at most 471 reads a tick of 500, 71 ticks the longest wait.

**Step 5b, regions priced** (proto/tiers-regions, ce0b53b4, never merged; the shelf's briefs/tiers-regions-result.md): by the rule set before the runs, not worth building. Ticks without a heading: +2.3 ± 9.7 on cold ground and -0.8 ± 6.5 on routed, over 48 worlds each, where a fall of 15 was asked. Units going to builds that find nobody fall from 18 to 9 % and from 17 to 8 %, and labels and asking cost as much as that saves. Memory 8.5 MB a class at 1,000 places, 12.6 at worst. Both findings carried from flow are answered for this consumer: 35,285 refusals checked against whole fields, none wrong; every unit paid, though not timed. astra's review: the verdict stands, and it rules out this priced consumer and not every cheaper one. Its low finding: the stand-in burst counts attempts, not edits applied. The owner has the question (sheet regions), as criterion 3 names regions.
- Step 8b (task/tiers-promotion, 2cfc4000): a mob is the full tier's only after its place passes a check over held ground, in one round with the falls. 128 due at once and fitting: 12 ticks, 4736 reads, at most 407 in a tick; 48 falls beside 48 checks: all in the full tier after 33 ticks, a check waits at most 4; a round takes 15 us p99 on gpc21. check, analysis and the suite pass (2135), each test seen to fail with its fault. Review: OPEN 2 (a climber's check asks what an onlooker sees and not what the step holds; a lifetime maximum under a phase's name), in the fix round.
- Step 8b at 0b13450e: both findings mended (a climber's check asks one shared step with no input, 45 reads in the test; the longest wait is one figure of the run), check, analysis, the suite (2138, 131 s) and mork-capi pass; the verification says MERGE, no findings. It merges after step 8a, with 8a's squash brought in.
- Step 8b on the reference machine at 0b13450e (20261223T104247Z-scenario-world): every budget holds but the known hunt128 tick, p99 8703 us of 8000, between the last two like runs (8959, 8447; B-IZCKTFB64LTVZQRD). One mob was promoted in the run, none held back, no check waited, so the run does not exercise a crowd coming back.
- Step 8a merged as 928970fc: gate CI 51314808958 on the squash's tree, suite-named 3 of 3. Step 7 (task/tiers-gates c57aa49c, gpc21, unjudged): the burst of 4,096 edits crosses held routes 159 times and its tick p99 reads 3295 us with no overrun, but no edit rebuilds a route in use in any phase, so the run fails its own check. Edits restart builds 39, 47 and 422 times. A slot an edit dirtied waits while any hunter of its class has a goal and no route (DESIGN.md, 3), and some hunter always has: the oldest waited 532 ticks. What that costs in play is being measured (proto/tiers-rebuilds; the shelf's briefs/tiers-7-rebuilds-measure.md), then it goes to the owner, since criterion 1 asks for the rebuilds.
- Step 7 on the reference machine (c57aa49c, 20261223T113247Z-scenario-world, exit 1): P256 with its burst misses the 8 ms, p99 9855 us and p95 7359, with no missed tick and no overrun. Its 94 ticks with 44 edits each take at most 5.6 ms, and the phase with edits in every tick has 5582 at p99, so the slow ticks are the quiet ones after the burst. A fixed spin reads 25 us in the edited ticks and 106 at hunt128, so a clock that sinks when the thread is mostly idle is the likely cause; the quiet ticks' own spin was not kept, so it is not shown. No edit rebuilds a route in use (116 crossed one, 36 restarts). Navigation's own p99 is 2.3 ms. hunt128 8831 us, r128.concentrated 6783, run 8127. New: r256's desk phases fail their share of builds, 1146 and 412 applied of 2400 due, where task/edit-yield's run passed; the players sent only 1974 and 693. On gpc21 the same commit sent 2301 and 2385, so it is not explained.
- Step 8b is on main as ef2baee8, with CI and suite-named green: a mob is stepped in full only once its body overlaps nothing in held ground and something bears it, checked in the reduced tier's round and its reads; the report and scenario-world give promotions moved and held back and the longest wait.
- Step 7's two questions (79970500, 80b2d662, eefc7373 on task/tiers-gates; check, analysis and the suite pass, 142 s). The desk phases of r256: the players run out of blocks within reach. Alone on gpc21, without P256, R256 fails the same way twice (1353 and 1186, then 1672 and 1185 builds sent of 2400): the gather leaves four of eight on a lip, and after the first burst nothing is in reach under them; no clock, no queue and nothing of P256's, which has its own server. That rob1's 693 is the same is an inference until its run prints the footing. P256's burst p99: by the medians a quiet tick does about 90 spins of work at a spin of 64 us and an edited one 208 at 25, which points to the clock; the tail's own spins are printed from now on, and the reference machine runs it.
- What an edit costs a route (proto/tiers-rebuilds 5e13376c, never merged; 32 worlds of 256 hunters, 1000 ticks with P256's walls laid at 44 a tick, against the same worlds without walls; ± is a standard error over the worlds). Today's order rebuilds no route that an edit dirtied, in any world: the followers get a new goal's field (54 %) or lose the route (46 %) first, after 33 ticks in the median, 111 at p90, 274 at the longest. Hunters held at a wall for over 150 ticks: 12.2 ± 2.0 of 256, against 3.2 ± 0.8 without walls, and 0.3 of them mostly on a dirtied route. A turn for dirtied routes, by how long their followers have waited (rule a), rebuilds 3.6 ± 0.4 a world and shortens the dirty spells (p90 83 for 107); held over 150 falls by 2.8 ± 1.2, which is weak. In the server's own phases its runs differ too much to tell, and it may lengthen the wait for a first route (every_tick, one run each: 18 and 85 hunters without one over 150 ticks). Rule b changes nothing. At any tick 26 of 256 are without a route, 19 without walls: they turn to another target or lose their slot, and broken ground is not the cause (14 % stand cut off either way). So criterion 1's 'the run shows route rebuilds' needs rule a or other words: a question for the owner.
- Step 7's second run on rob1 (eefc7373, 20261223T123808Z-scenario-world), three checks failed. P256's burst p99 9215 us of 8000: the clock, not work. Its slowest quiet ticks do 101 spins of work against a mean of 98, at 98 us a spin against 61; the edited ticks do 203 at 25 us and take at most 5.7 ms. Edits crossed routes 181 times and restarted 35 builds; no route in use was rebuilt. hunt128 p99 8575 us at 106 us a spin throughout, its tail 85 spins against a mean of 59, so there the tail is more work as well. R256's desk: all eight players stand on two spots, 15 -65 0 and 13 -64 0, and end with nothing in reach straight down (297 and 0 of 2400 builds): the workload's fault, to be laid on level ground. No run at full clock has been taken.
- R256's builders, task/tiers-gates 945c2969, 2026-12-23: the bursts dug out all the players could reach (nothing in reach for 1917 and 2400 of 2400 due on rob1), so the crowd now stands on a laid floor of rock, 16 voxels deep, laid anew before each desk burst. gpc21, one run: applied 1600 and 1450 of 2400 beside the desk (the check needs 1200), was 0 to 1155. check, analysis and the suite pass (2127). Open: rob1 is untested, and desk.spread now refetches 211 chunks as the edit pool fills, so its bandwidth is not compared with older runs.
- Step 8c's walk, task/tiers-walk, the fix round at e1195fcf: the review's six findings are mended (e4759c69..e1195fcf), four of them with a test that failed with the fault put back. check, analysis and the suite pass (2187), and the world scenario with L512 on gpc21 (unmeasured): reduced stage 226 us p99, longest wait 1 tick, 443 promoted and none held back, 116 to 128 told, the farthest at 49.6 m against the plan's 48. Its verification runs; L512 on the reference machine is owed.
- The verification of task/tiers-walk at e1195fcf: MERGE, all six closed and nothing new (briefs/tiers-walk-verify-result.md on the shelf). Owed: L512 on the reference machine, on the performance governor, and the owner's look at a far crowd on a demo server.
- Straight pursuit near players, and bashing after it, are designed (shelf, drive-calls/2026-12-23-walk-and-bash/straight-DESIGN.md and bashing-DESIGN.md). The review asked for 14 changes; its follow-up left 6 open, each with its smallest change, and the lead made those without another look. The owner's nine questions are on walk-and-bash.ask.json there.
- A demo of far mobs walking, for the owner: 128 zombies 18 to 45 m about the spawn, on e1195fcf, :7786 of gpc21. With nobody joined they walked 805 m in 423 ticks.
- Straight walking, step 2 (task/spacing 8a167f6d, on tiers-walk): a kind's spacing is an entry of its own and its table the sim's. The pack courses' trace is byte for byte the same before and after; check, analysis and the suite pass (2191 tests, unmeasured). In review. At its merge: the refs to nav/separation.rs in D-RKBGQLEFAYO4LGIZ and B-4OQQ2UZS2VYSMK4C move to spacing.rs, and D-SAINYWY2CZTTDPCV lists spacing.
- Step 2 of straight walking passed its review: one medium (two statistics read under two locks) and one low (a lint guard lost) mended in 96c29568, and the check of the fixes found nothing. The suite passes (2191). It merges after tiers-walk.
- Step 8d, L512 on the reference machine on performance (d8da0e07 = task/spacing with task/governor-everywhere, run 20261223T175133Z-scenario-world, others 0.0 %): the reduced tier p99 338 µs and mean 194 µs of the 1 ms the step allows; tick CPU p99 2.21 ms of 8 ms; longest wait 2 ticks; 29,068 turns, 253,122 reads, 5,472 m walked over the hold. R128 concentrated 2.40 ms, R256 in its own figures. The run as a whole failed one check, r128.spread's: its 120 mobs are placed out to the interest's edge on the premise that nothing steps them, and they walk now, 1,577 m together, so some left the interest and each client was told of 125 of 127. The premise is mended on task/tiers-walk before it merges.
- P256 on the reference machine, performance, task/tiers-gates at b27be4fa (run 20261223T195613Z-scenario-world): p256.burst tick CPU p99 5311 of 8000 µs, 0 missed ticks, 256 of 256 hunting, all 4096 edits changed a voxel, with routes still in use and give_up_s at 5. Every other check of the world scenario held but one budget: r256.edits.desk.spread 637 of 620 kbit/s, which waits for the owner (task/edit-burst).
- task/tiers-walk at 270b4f78, main merged in, on the reference machine on performance (run 20261223T210557Z-scenario-world, others 0.1 % before it): exit 0, every check held, r128.spread's too. L512: the reduced tier p99 334 µs and mean 199 µs of 1 ms, tick CPU p99 2207 µs of 8 ms, longest wait 1 tick, 0 missed ticks. CI 51434831173 is green.
- Straight walking, step 4 (task/far-slide 9d089906, on tiers-walk): a far hunter keeps the axis that is free, and one table of 18 courses ends in the same places, within 0.15 m, near a player and far from any; the old far walk fails seven of its rows. check, analysis and the suite pass (2235, unmeasured). One pressed on a wall at a slant reads 26 voxels a turn, was 18. Between turns it faces along the wall, where a near one faces its goal, which the design does not say.

## Harvest
- [x] learning: a mob steering straight at its player ignores `drop_limit_m` and walks off cliffs, where a route never drops more than it; a hunt that counts time not hunted favours the mobs that fall
- [ ] learning: a cache of read voxels narrower than the widest box counts voxels twice, and can refuse a fall that is within the allowance (step 8a)
- [ ] backlog: a mob on a ladder that is dug out, or one that flies, never comes down with nobody near (step 8a)
- [ ] backlog: a large crowd falls in slow motion, some 41 served a tick and 12 times slower at 512 (step 8a)
- [ ] decision: what bears a climber and a flier when the full tier takes a mob back (step 8b)
- [ ] backlog: a hunter far above or below its player leaves the sim's reach and holds its target unstepped
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: two phases' CPU times do not compare on the reference machine, since a mostly idle thread runs at a quarter of its loaded clock; time a fixed spin beside them. It explains why 32 and 128 hunters both read 16 ms.
- [ ] learning: a graph step was priced four times over a field's unit, so a budget in units bounded no time; and graphs starve the routes in a pursuit, 98 % of the units and nine fields in 1,000 ticks.
- [ ] learning: a harness that asks the desk from one thread an edit takes 3 ms from the sim's tick without a single edit; and a stage timed by the wall clock reads up to 1.8 times its CPU while those threads preempt the sim.
- [x] learning: a phase that runs first leaves its graphs to the next, so a comparison of route budgets needs a fresh server for each variant.
- [ ] learning: raw ticks are kept until the review of what they back is closed; counts deleted at cleanup left a claim with no outcome.
- [x] decision: light is flooded only as far as the seen threshold reaches, unless a phase's sky floor reaches it (with step 2).
- [x] decision: one lookup, inside the field's box, gives a follower's cell, and what it finds unbuilt is ground its build must have; the next goal is the one whose hunters have together waited longest for a route to it, a wait that ends however the route came (with step 3).
- [x] decision: a field stops at its followers and answers only below the key it stopped at; a build looks for its followers as it goes, and an uncovered one marks its own goal's slot, never the build (with step 3b).
- [x] learning: a cohort that has chosen anything cannot judge it; each choice between arms used up its worlds, so a gate names seeds nobody has run (with step 5)
- [x] decision: mobs look at a player every fourth tick by the player's actor id, and act on a sight only while its handle and look are the last; amends D-4OTYUR435IV4DNRU, D-3YO6ARPK7A6DEFIM, D-REOPG6HUGDUPRJMU and D-V7BDVW6K5X63QNOG (with step 4).
- [x] decision: a graph is built by the column where a field asks (with step 5).
- [x] decision: a mob is wanted in the full tier by position, and stepped once the box its step can read is held: D-7ZSMOGYIDFXYGOEJ (with step 6).
- [ ] backlog: when ramps open, count the slope reads in a mob's box and test a mob at the edge of held ground beside a slope (with slice/ramps' step 6).
- [x] backlog: B-YHZKS4NJBEIHOW4T is answered by the short flood and the staggered looks, on main since 61a20025, and dropped.
- [ ] backlog: B-IZCKTFB64LTVZQRD closes as PLAN.md, Verification says; drop it when that has merged.
- [ ] backlog: regions and the build's region prepass with their two open findings, if the owner moves them out once they are priced.
- [ ] learning: a scripted horde's own players drift apart as they pace, so a placement that asks for all of them near finds nowhere; ask for some player (with step 6).
- [ ] perf: done, the tick attributed and the cuts priced on the reference machine: R128 concentrated 16.1 ms raw p99 today and 5.8 with the prototypes, P256 with its burst 19.5 and 6.1 to 8.0, L512 16.7 and 5.9. Not done, any of it in the product. Gaps: 504 mobs close (9.1 to 10.6) and a pursuit edited in every tick (9.9 to 11.3) are over the budget; R256's downlink and the reduced tier's real price are unmeasured.
- [x] learning: when hunters first get a route, and the share of steps without one, swing widely between runs of the same code on a loaded host (hunt32's median first route 76 ticks and 334, its share 59 to 79 %), because a server's ticks follow the wall clock. Compare such counts on hunts driven by ticks alone, and by headings missed, not by slots held, since a slot's field need not cover its hunter (with step 3)
- [ ] learning: what is staggered by the tick's number starves some ids for good when the sim skips periods, since a skipped period keeps its number: on a server that misses every other tick, half the phases never come. Stagger by a count of the ticks that ran
- [ ] decision: a hunt's stage figures are kept tick by tick only while someone has asked for them, and reading them never makes the sim wait (with step 1)
- [ ] decision: a goal's cell is kept until ground it could have come from changes, and is looked up again after a build that failed (with step 1)
- [ ] learning: a course that stages sight waits for the player's first look and tells a fresh sight by the look's tick, and a staged occlusion leaves room for up to three ticks of walking (step 4)
- [x] backlog: the `allocation` binary without `mise run assets` aborts with "is not unpacked", where it should say what to run
- [ ] learning: most time hunters lose above their player starts more than 7.5 m up, half of it where they are not stepped; and a route that drops mostly replaces a fall, since a mob without a route walks off the cliff anyway (step 4b)
- [ ] backlog: for the owner in play, step 4: a mob may notice or lose a player up to three ticks later, stand a moment where its prey left, go for whoever was nearer a moment ago, and miss a glimpse under four ticks
