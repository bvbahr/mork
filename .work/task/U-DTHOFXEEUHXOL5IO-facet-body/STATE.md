---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'A player''s and a mob''s box walk, land and stand, and a player''s jumps, on facets and on cut or placed blocks without sticking, sinking in or passing through: in low tunnels, at the seam between facets and blocks, at cliff edges and under roofs of rock, on the trial''s rough field and on a calm one, shown by tests that each fail with the fault they name'
  - On gentle natural ground a single block is walked up wherever it stands and two are a wall, for a player and for a mob that slides along a wall; or the owner is asked again with what was found
  - What a body does on ground past the steepness limit, going up, going down, jumping and falling onto it, follows one stated rule
  - The server's step and prediction's replay of the same input agree, over edits as well
  - What a body's step costs on facets is measured against today's on the same machine, for one player and for 256 hunters, against a limit written down before the first run, and the choices that would make it cheaper are weighed
---

# task/facet-body

## Purpose
Show that a body's box can move on facets at all, before anything else of the faceted ground is built (D-BBQJOQ6UQIO44Q34).

## Scope
In:
- the shape a body meets: a voxel's part of the field where it is unmarked, a whole cube or nothing where it is marked (D-BBQJOQ6UQIO44Q34)
- walking, landing, standing, jumping and stepping up on it, for a player and for a mob in the full tier, and the questions beside the step: whether a body overlaps the ground, what it rests on, what bears it
- a rule for ground past the steepness limit, and a step that counts blocks
- what it costs, and what could make it cheaper
- what a mob in the reduced tier would read to stand on the same ground, as a design; its code is slice/faceted-ground's
Out:
- anything a player of main meets: main's step on main's voxels stays as it is, bit for bit
- the generator, drawing, rays, digging, the wire and the save (slice/faceted-ground)
- a car (milestone/vehicles)

## Context & constraints
- The step is one pure function every actor and prediction's replay share, and a replay on another host has to land where the server's step did: basic f32 arithmetic in a fixed order, no host trigonometry (core/src/movement.rs, D-PEN2IMC2LDAPWBO2, D-276Z5EFVMZJ73CIW).
- The trial's field and its rules for digging and placing are on task/look-ground (core/src/look_ground), in f64 and not to be merged. Its walk follows the height under one point, so it says nothing of a box.
- task/look-study's DESIGN.md, "The ground", holds the design and what the trial left open.
- slice/tiers and slice/bashing work in the same code on main, led by mork-lead-1. This is proved on a branch beside them.
- The owner, 2026-12-23: up to 50 degrees, players and zombies alike; a single block is walked up and two are a wall; "let's also measure and see if there are choices we can make to improve performance".


## Next
**Built and measured:** steps 1 to 7 (PLAN.md), and the cure for walks that stand beside an open way: a walk goes along whatever stops it (`facet-body/slide.md` on the shelf; in task/building-plans since 8dbc212a9). Reviewed by astra, mended in one round and checked once; the climb's limit for a way off the ground was taken out after that check and is a backlog item of its own.

**Now:** nothing is left to build or measure here. The unit closes when the new ground goes to main.

**Settled (owner, sheet `narrow-gullies`, 2026-12-28): step 4c2, the cure for a body held between two steep sides, is dropped and kept as a backlog item (B-PBPNAPI6NS5TVLIL).** Over 43,491 places of the game's ground the cap held no body fast, and one capped tick in 247 million lay in a gully. Against it: in the made-up gullies 18 of 19,968 walks still stand after 4 s. All of the trial is on the shelf (`facet-body/step4c2-branch.diff` and its report).

**Settled (owner, sheet `hanging-blocks`, 2026-12-25): a block that hangs in the air, with nothing under it, counts as two and is not walked up.** That matches `cube_level` in `cells.rs` as built, so no code changed; hanging blocks A and B are criterion 2's accepted exception and no longer open (DESIGN.md, section 3). At 30 Hz a jump reaches 1.20 m (player), 0.65 m (bogling, zombie_1), and 0.27 m (gorehorn), so from where the walk stopped, a jump gets every mob onto A from its high side (0.08–0.32 m), only the player onto A from its low side (0.66–0.73 m), and no kind onto B (1.27 m). On the rough field itself (`U-DTHOFXEEUHXOL5IO-step4c-block-a-jumps.txt`), from A's high side a player who holds forward vaults clean over A at +0.800 m above its top and lands past it (`[-64.04, 9.78, 218.2]`), and releasing forward over A lands and stands on A (`aimed_on=true`).

**Open, for slice/faceted-ground:**
- a crowd in a gully: 256 hunters there still take 29 ms a tick with the cap (step 7);
- a crowd that presses at one steep bank: a body at the cap of 384 sweeps costs 167 µs a tick (step 7, the gully's), so a tick has room for a few of them, not for a siege. In a siege of 256 at seven kinds of steep ground no body came to the cap, and the whole tick kept its 8 ms, the slanted bank nearest at 7.62 (Evidence). What eight players add isn't in it;
- in such a gully a replay's 5,200 sweeps hold 13 whole steps with step 4c's 384-sweep cap (8 to 9 without it, 12–13 in tests): beyond that the client shows the server's word;
- whether content's longest lead and the limit on stale input stay as they are, now that a replay is bounded by its work.

**For the owner to feel, too:** a walk against steep pieces parts from today's by millimetres to centimetres a tick (step 3b). Now and then, pressed at an angle against ground too steep to climb, it stands still where one would expect to slide along: 33 walks of 38,400 in pairs with today's step, 58 with the new one, until one turns. Nobody has felt it, as nothing can be played yet.

**For the owner to feel once the ground can be walked:** a body that lands faster than it walks brakes at once, where today it takes some ticks. A flier whose flight is revoked is the case in play.

**A body can be held fast between a floor and a roof.** In the bench's gully, with 1.5 mm to spare, a body let fall 0.01 mm comes to rest 1.5 mm off the crease and against the roof, and walking moves it neither way: a climb has no room to begin. The step up does not change that, as nothing there is marked and a step needs room for the head too. The cap holds walks there too: of 720 walks in the bench's gully one (seed 11, zombie_1, walk 30, yaw 13124 from `[5.1215, 5.62151, 2.0]`) moves `0.036 m` in 30 s against `28.066 m` without the cap, and the 12-gully owner probe at own sizes (`/opt/coding/share/mork/facet-body/step4c-held-probe.txt`) found `8/14,080` held at `>= 10 mm` spare (`1` held all 30 s at `200 mm` on `player s=60° l=15°`) and `7/5,888` at `< 10 mm` on standing grounds, disproving recommending that the cap stay as-is (all 10 checked cases free on a `0.5°–2.5°` turn, `7/10` under `±2° @ 2 Hz` sway). Freeing them is B-PBPNAPI6NS5TVLIL.

**The worst sweep is 0.283 µs, over the bound of 0.19 and clear of the stop at 0.38** (PLAN.md, step 1). A hunter's turn of 15 pieces, as far mobs now walk, is far more sweeps than the count that decision rests on; step 3 weighs it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
No criterion is met whole. What a throwaway prototype showed of the design stands in DESIGN.md beside each claim. Its source, results and the traces of its failures are on gpc21 in `/scratch/agent1/mork/facet-body/`, and go when this task closes.

The cost limits were committed (42f7f013) before the prototype first ran, and the bound for a sweep before any bench.

**What a sweep costs** on the reference machine (rob1, performance governor, quiet), `facet_sweep::bench`, p99 in µs with the gathering in it, against 0.19 and the stop at 0.38:

| commit | rough | rough, edited | calm | calm, edited |
|---|---|---|---|---|
| 695561a6, as first built | 0.347 | 0.603 | 0.370 | 0.662 |
| be9c96e6, six choices kept (DESIGN.md's table) | 0.213 | 0.285 | 0.216 | 0.295 |
| 0210a6a3, a seventh: a gathered cell keeps its ground's planes | 0.200 | 0.268 | 0.206 | 0.279 |
| 826799f5, the code review's fixes | 0.204 | 0.270 | 0.211 | 0.283 |

At 826799f5 a pass of 256 turns of one gathering and one walk of 13 sweeps, p99 in ms, against 1.3: rough 0.821, rough edited 1.072, calm 0.837, calm edited 1.108.

The gathering alone is some 0.03 µs of each. No choice changed an answer: 645,120 sweeps for each of three seeds agree with a plain reference, and each choice's own fault fails that comparison.

**After the code's review** (8b10b023) a tetrahedron that is only touched is no longer told as the face met. Over 645,120 sweeps for each of the seeds 23, 1, 2 and 3 no distance differs from the old rule's, and 504 faces do. Timed on the reference machine since, the sweep is 1 to 2 % dearer.

**Step 2** (`movement/facets/walk_tests.rs`, `slide.rs`): 25 tests, together well under a test-second. It covers criterion 3, and criterion 1 on natural ground that is open above; blocks and what hangs low wait for step 4. Not tested: section 4's two 60-degree pieces with 2 mm of level between them, for which no depths at the corners were found. Loading content does not yet call `walks_on_facets` (slice/faceted-ground).

**Step 3** (`movement/facets/reach.rs`, `reach_tests.rs`, `facet_step::bench`). Every base-game kind at 30 Hz gathers within 3×4×3 cells walking, 4×4×4 falling and 3×3×3 rising, and no test reads past its reach. At 300 times the base count, seeds 6 to 9, all of the core's facet tests pass. The shared walk answered 55 jumps in 5,590 ticks as asking and walking apart did, with 36,176 sweeps to their 54,684.

Nothing in the code bounds what the parts of a leg drop together: `follow` lets each go down by a part. The ground does, as what bears a box falls by no more than the limit's slope but where a cube or a cut ends. Over the core's facet tests at 300 times, seeds 6 to 9, what a tick's parts dropped past that slope came to 1.14 parts at most, where the reach has 4. A tick that dropped further than its reach would stop at the edge of what was gathered and count as standing there for that tick, and the next one gathers again, so nobody falls through.

Sweeps of the bench's cases, mean, p99 and most over 15,360 (a replay is of 12 steps), with the stand-ins for the step up:

| | hunter's turn | replay | player's step |
|---|---|---|---|
| patches, four grounds | 9 to 10, 52 to 66, 199 | 229 to 303, 1,255 to 1,407, 2,086 | 19 to 25, 121 to 131, 233 |
| gully under a roof | 695, 1,024, 1,024 | 9,112, 9,600, 9,600 | 759, 1,024, 1,024 |
| pressed against a wall | 15, 15, 15 | 107, 108, 109 | 9, 9, 10 |

In the gully most are the question whether the body is borne (554 of a turn's 695), and no raised move met anything. On the patches, 10 to 19 % of the raised moves of hunters' turns met something, and 19 to 44 % of those in replays. Against the wall, which no jump clears, a hunter's turn asks from each layer up to its apex.

**What a step costs** on the reference machine (rob1, performance governor, quiet), `facet_step::bench` at f65dbe36, 10,000 of each, p99 (`/opt/coding/share/mork/facet-body/step3-rob1.txt`):

| | rough | rough strewn | calm | calm strewn | limit | stops at |
|---|---|---|---|---|---|---|
| 256 hunters' turns over today's, ms | 0.67 | 0.90 | 0.66 | 0.76 | 1.3 | 2.6 |
| a replay of 12, µs | 289 | 409 | 271 | 347 | 167 | 334 |
| a player's step, µs | 30.9 | 40.4 | 30.9 | 35.0 | 15 | 30 |

The hunters are within. The step is past twice its limit on all four, the replay on the two strewn ones. A step in the gully takes 388 µs, a hunter pressed on a wall 0.17 ms a pass and its step 4.9 µs.

**The cheaper step, tried in throwaway code** (gpc21, `U-DTHOFXEEUHXOL5IO-cost2-*` in `/scratch/agent1/mork/facet-body/`). By the bench's own percentile today's step gives the reference run's counts exactly. Sweeps at p99, stand-ins included, with the set that was reviewed as not sound between the two:

| today / reviewed / mended | rough | rough strewn | calm | calm strewn | gully |
|---|---|---|---|---|---|
| a player's step | 131 / 32 / 40 | 130 / 30 / 39 | 128 / 30 / 37 | 121 / 28 / 36 | 1,024 / 20 / 197 |
| a replay of 12 | 1,407 / 379 / 459 | 1,406 / 351 / 441 | 1,299 / 346 / 441 | 1,255 / 308 / 394 | 9,600 / 240 / 1,860 |
| a hunter's turn | 66 / 34 / 35 | 58 / 34 / 36 | 62 / 29 / 32 | 52 / 28 / 32 | 1,024 / 10 / 197 |

- *The dear steps,* those of 45 sweeps and more, are 7 to 13 % of a ground's with today's step. Nearly all are grounded bodies against a slope they cannot climb: six or seven parts refused as not borne, three to five as too fast, each with its own question whether the body is borne.
- *The review's cases* as eight tests: today's step passes all, the reviewed set fails seven, the mended one passes all.
- *All facet tests at 300 times the count, seeds 11 and 12, assertions on:* all pass. No overlap, no body stuck or hanging, both bounds of the climb held, nothing read past the reach.
- *Whether a body is borne* is answered as by the turned fall but at 54 of 232,731 places of three seeds. At each a body on a steep facet would slide some 10 mm onto ground that bears, within 2 mm of the depth that decides.
- *Walks in pairs,* 38,400 over twelve seeds, player and zombie_1, 120 ticks: the way made good is 0.1 % less to 0.8 % more in each row, 323 walks end half a metre or more further and 255 behind.

| walks | the six seeds the rules were made on | six fresh ones |
|---|---|---|
| held up, today / mended | 5,115 / 5,003 | 5,129 / 5,010 |
| stand for good where the other gets on, today / mended | 15 / **0** | 25 / **10** |

- *What the walks behind or held up only by the new step go back to,* 433 in all: 220 to raising the feet for several parts at once, 30 to that with the fewer lengths, 15 to the way down in parts, the look or a pair of rules. In the other 168 no rule loses the way alone and leaving out any one of them mends it, so they hang on where a part happens to end; 73 of them end half a metre or more behind. The two on untouched calm ground that the trace marked as without a steep facet have one of 53 degrees.
- *The ten that stand for good:* a facet of 50.2 to 81 degrees at each, four of them on calm ground. Today's step leaves three of them within 25 to 111 ticks and the others after 10 to 30 s of creeping. All ten go back to raising the feet for several parts.

**Step 3b as built** (a8a17a79), sweeps at p99 by the bench, stand-ins included (a step's are at most 6, a replay's 72), with the gully under a roof beside:

| rough / rough strewn / calm / calm strewn / gully | today's step | the feet alone raised (4f6aadd0) | and the look (a8a17a79) | stops at, without a stand-in |
|---|---|---|---|---|
| a player's step | 131 / 130 / 128 / 121 / 1,024 | 110 / 113 / 104 / 99 / 900 | 81 / 81 / 81 / 77 / 1,028 | 57 / 40 / 57 / 40 |
| a replay of 12 | 1,407 / 1,406 / 1,299 / 1,255 / 9,600 | 1,228 / 1,250 / 1,138 / 1,095 / 8,624 | 952 / 907 / 872 / 850 / 9,648 | 750 / 530 / 750 / 530 |
| a hunter's turn | 66 / 58 / 62 / 52 / 1,024 | 55 / 56 / 56 / 49 / 900 | 53 / 55 / 51 / 47 / 1,028 | |

- *A look is counted as one sweep* and walks the cells once for what were two or three sweeps, so it is dearer than one.
- *The look and the turned fall agree* wherever asked, in every build with assertions: the facet tests, the bench's samples and the pairs. It hands 91 of 18,920 questions on the patches to the fall, so a look of more faces would save little there.
- *Pairs on the twelve seeds,* today's step and the new, each held to its own walks of 38,400: half a metre or more further 74, behind 122; stand for good where the other gets on 33 and 58, the player 17 and 49. PLAN.md asks no more than today's step for each kind, so on these seeds the player misses by far. The trial had found it of three halvings (some fifty walks); the quarters it was cut with are what had none there, and not on the step as built. The look changes no walk.
- *Quartered lengths* (a part, its quarter and its sixteenth; the step's distance in the measure 3.3 mm), by PLAN.md's four marks: the constructed cases pass, the 44 mm strip on the four sides as with the halvings; the player stands for good where today's step gets on 62 times to 29, zombie_1 22 to 23, none held fast; 191 walks behind against 122; a step's p99 goes from 81/81/81/77 to 81/81/92/87 and a replay's from 952/907/872/850 to 916/872/943/931. Three marks missed.
- *The measure for "beside a facet past the limit",* asked at the mark and within a unit, failed 28 of today's 33 and 55 of the new 58. PLAN.md's "13 of 33" is the player's figure alone, as this file first had it.
- *The mended measure* (where the body ends, within an eighth of a climb's first length, 6.6 mm; 4000286d): today's step still fails 15 of its 33, the player 11 and zombie_1 4; the new step none of its 58. **Today's places,** each looked at (`U-DTHOFXEEUHXOL5IO-step3b-pairs-places.txt` in scratch): 11 of the 15 are corners of cubes and cuts on strewn ground, both ways of the walk met at once by a cube or a cut face and no steep facet within 0.5 m, which the words "facet past the limit" do not cover; the other 4 are one place on the rough field, chunk [4,-2,24] near [3.0, 7.9, 7.1], with a steep facet 6.8 to 8.3 mm off. With a cube or cut face met there counted too (8e0669c2), today's 33 are 18 beside a steep facet, 11 before a cube or cut alone and 4 before neither; the new step's 58 are all beside a steep facet.
- *The 44 mm strip on a half turn's planes,* from 8.5 mm before it, holds today's step and the new one alike, so the test leaves those two sides' nearest start out.
- *The sweep cap* (3f875bbd): 75 at p99 and 15.1 on average, capped at 88 and 17. Seen red with the look out (104) and with `AT_ONCE` at 1 (18.8 on average, 78 at p99).
- *The climb's named faults,* each alone, all seen red. "A refused facet not climbed again" is red only where the facet is remembered for the whole tick, not for one leg.
- *All facet tests at 300 times,* seeds 27 and 29, assertions on: all pass.
- *The bench's stand-ins* (0aa7d40a), sweeps at p99 on the four patches with today's, the leaner one and none: a player's step 81/81/81/77, 79/78/78/74 and 75/75/75/71; a replay of 12 952/907/872/850, 926/874/837/814 and 880/837/801/778. The leaner one is without section 3's whole raise of a body too low for its feet, which none of the bench's bodies is. For the reference run: `mise run deploy U-DTHOFXEEUHXOL5IO world --ignored --exact facet_step::bench`.

**After the code's review of step 3b** (463a858c to 4293173d). The sweeps at p99 are the ones above to within 1 for a player's step and a hunter's turn; a replay of 12 is 930/907/873/850 with today's stand-in and 858/837/802/778 with none. Pairs on the twelve seeds: stand for good where the other gets on 33 and 59, the player 17 and 50, before a cube or cut alone 11 and 0, before neither 4 and 0, half a metre or more further 74, behind 122.

**Held fast, asked from where the body ends: one of the new step's and one of today's.** The new step's: seed 31, zombie_1 on strewn calm ground, from chunk [8, -1, 28] at [0.706, 0.000, 7.472], yaw 42235. It falls some 8 m into a hole and stands at chunk [7, -2, 29], [6.35, 0, 4.35], cut faces below and on all four sides within 0.3 m, where no heading gets 0.5 m away in 30 ticks and a jump rises 0.53 m, not out. Today's step, put there, gets no further either; from the same start it does not come there. The step before the review's mends does the same. Today's one: seed 7, zombie_1 on strewn rough ground, chunk [4, -1, 25] at [5.401, 7.726, 6.825], yaw 48238; it stands at [5.35, 6.00, 5.85] of the same chunk. The voxels' middles show a dug pit of two by two round each, which does not prove either shut in (`/opt/coding/share/mork/facet-body/step3b-pits.txt`).

**The facet tests at 300 times, seeds 71 and 73, fail in two tests,** at 0caa78ac and at ec638a9b alike:

- `bodies_under_low_roofs_and_hanging_blocks_stay_clear_and_none_hangs`: salt 43991598109912 (seed 71) and 40754310238348 (seed 73). After two seconds without input the body has no footing and creeps, at 0.003 and 0.05 m/s along x and z.
- `a_walk_on_calm_ground_stops_only_at_a_facet_past_the_limit`: one place, chunk [8, -2, 29] near [2.05, 6.91, 0.25], the player with yaw 33153 and zombie_1 with 34359, between two facets of 49.5 degrees.

**Both faults traced.** Both fail with today's step (`today.rs`, step 3's) too, so neither came with step 3b.

- *The body that does not come to stand is the step's fault.* It lies in a crease of two steep faces (56 and 64 degrees) whose line as their planes give it is all but level, but what it rests on falls away by some 110 units for every 92 along. Each tick's fall touches, is turned along that line for 0.6 of its 27,962 units of fall, meets nothing there and is given up (`turned`: a turn that meets nothing has left the faces), and the speed is held off the faces, so the next tick falls from rest again. The body gets down 0.1 mm a tick and stands after 167 ticks (seed 71) or 18 (seed 73). It asks for a rule on what is left of a fall that has left its faces. The test fails at 4f6aadd0, where it came in, and on 71f39eb5's step given that test.
- *The stop on calm ground is the test's question.* The body stands on the edge between facets of 49.6 and 53.3 degrees. Straight toward -z the ground under its box rises by 1.243 a metre along that edge, past the limit, and by 1.171 for the first 3 mm before it. The climb halves a part three times, to 6 mm or so, so it stops short of the 53-degree facet, which lies under 1 mm off and not within the test's 2 units. It then creeps along the other facet. b74d7f27's step does the same from that state, unit for unit; the test first fails at 0b0ace2c, which changed which places the walks come to.

**Shut in or held fast** (`pairs.rs`, eff74394; twelve seeds): of every lasting stop that none of 16 headings leads away from, 610 of each step's are shut in and none is held fast, the two above among the shut in. 609 of each are zombie_1's and 1 the player's. That is the measure's doing as much as the ground's: in a pit of two by two, a body 0.7 m wide has 0.42 m from corner to corner and one 0.6 m wide has 0.57, so a player in such a pit gets "half a metre away" within it and is not asked further.

**The turn of a fall as before the review** (986d2c4f): the pairs' rows and places are the ones after the review, so the first finding's mending moved none of them; the sweeps at p99 differ from those by 1 at most.

**The facet tests at 300 times, at eff74394:** seeds 79 and 83 pass, the two slow tests with them. Seeds 71 and 73 fail in the two tests above and no other.

**The calm test asks as the pairs do** (e1bf330f): a facet past the limit within the climb's shortest length (`shortest_try`), not 2 units. At 300 times, seeds 71 and 73 pass it and still fail the low roofs' test. A climb held to the slope of the facet it met is red in it at both distances, at the suite's size and on seeds 3 and 11 at 300 times. Head room not asked is red in it at both, by a body in the ground before any stop is asked about.

**In doubt** (e1bf330f, twelve seeds): no end that a body is shut in at is got away from by the other step. Each step's 610 stay shut in, none in doubt, none held fast.

**The review's two faults in the tools, mended** (both shown failing first on a made-up ground):

- *The body's own box is led too* (d64e72d5e). A body 0.51 m wide on the rim of a pit 0.50 m wide, both steps refused by hand, was told as shut in and is held fast. Twelve seeds: each step's 610 stay shut in, none in doubt, none held fast.
- *The calm test's 6.6 mm is on the sides the walk asks for alone* (203bb5051), and 2 units elsewhere: a steep face 5 mm behind a body on a gentle rise is no longer a reason to stand. Seeds 71 and 73 at 300 times pass it; a climb held to the slope of the facet it met is red in it at the suite's size and on seeds 3 and 11 at 300 times.

Mended after step 2's review and in the runs since:

- A turned fall gained height, 0.375 m in one tick (`a_fall_into_a_gully_against_a_wall_never_gains_height`; `a_fall_beside_a_wall_gets_down_along_it`, and every tick of the random runs without footing).
- A face that leans back turned a walk's speed upward, and a body gained 2 m over 1.5 m of way (`a_fast_walk_into_steep_ground_is_not_thrown_up_it`). Only the bound over all height gained saw it, not the one over lifts.
- A climb that got on by a crawl left the wall to the face first met, a slope within the limit, so a body at a slant before a steep side crept a centimetre a tick (`a_walk_into_a_steep_side_from_a_slope_goes_along_the_side`, `a_crawl_cut_short_by_a_side_is_ended_by_the_side`).

**Stops on calm ground.** At 300 times the base count, seeds 3 and 11 to 23, every slow tick of every walk that stood has a facet past the limit that explains it, apart from ticks that land: those go by what the fall before left of the speed, and 3 of 28,451 standing walks have one that nothing met. The named fault, a climb held to the slope of the facet it met, is red at the suite's size in the places walked by hand (`a_walk_goes_up_a_slope_steeper_than_the_facet_before_it`) and in the random calm walks. With the turned fall's earlier code, the random runs at the suite's size stay green: only the gully test fails.

Random runs at 300 times the base count, seeds 11 to 22: no overlap after any tick, no rise without footing, no body stuck on untouched ground, both bounds of the climb held. On strewn ground, which has no step up yet, up to 7 of 900 players and 30 of 900 zombie_1 could not get half a metre by walking and jumping.

Sweeps, from a throwaway test on both patches at 30 Hz, speed reached at once, 3,000 grounded walks for each kind, patch and ground (each free of acts and strewn). A step is free where it made nine tenths of the walk's way, pressed where at most half. A turn is 15 steps on one heading, standing in for the mob's pieces, and free where all 15 were. Ranges are over the eight kind, patch and ground rows.

| | mean | p99 | most |
|---|---|---|---|
| step, free | 9 to 16 | 38 to 82 | 238 |
| step, pressed | 22 to 68 | 125 to 153 | 369 |
| turn, free | 140 to 216 | 356 to 631 | 1,413 |
| turn, not free | 306 to 712 | 1,385 to 1,850 | 2,357 |

On gpc21, `check`, `analysis` and `test` pass (the suite's time not judged there).

**Step 4a as built** (`b8a926a29`..`c6172959e`, `movement/facets/step.rs`, `cells.rs`, `fall_tests.rs`, `raised_tests.rs`).

- *Section 12's 20 rows for 4a:* all pass, and each named fault is caught alone — including plane (122 mm), sharp crease (116 mm vs 12 mm bound) and slope end (118 mm vs 4 mm bound) each alone in Row 5, slope end + block in Row 7 (2.123 m > 2.07 m, past `x = 3` m), dropping the rest of a fall alone in Row 8's made low-roof slot (salts 71 and 73 kept), `>= 75` units/tick in Row 11 (least 152), and the 1-in-360 plane at 0° for both `rests_on` and the tick fallback.
- *Sweeps at p99 by `facet_step::bench`* (`MORK_FACET_PASSES=1`), before (`822b1a0e3`) / 4a, with none and with today's stand-in (stops on the patches with none: 80 step, 880 replay):

| before / 4a (none; with today's stand-in) | rough | rough strewn | calm | calm strewn | gully | pressed |
|---|---|---|---|---|---|---|
| a player's step | 75 / **76** (81 / 82) | 75 / **75** (81 / 81) | 75 / **75** (81 / 81) | 71 / **72** (77 / 78) | 1,028 / **772** | 4 / **4** (9 / 9) |
| a replay of 12 | 858 / **861** (930 / 933) | 837 / **845** (907 / 915) | 801 / **808** (872 / 880) | 778 / **776** (850 / 848) | 9,648 / **7,248** | 45 / **45** (108 / 108) |
| a hunter's turn | 47 / **45** (53 / 51) | 49 / **47** (54 / 53) | 45 / **45** (51 / 51) | 41 / **40** (47 / 46) | 1,028 / **772** | 9 / **9** (15 / 15) |

- *All facet tests at 300 times, seeds 71 and 73, assertions on:* `93 passed; 0 failed` on both seeds (110.1 s and 107.7 s; `U-DTHOFXEEUHXOL5IO-step4a-fixes-300x-{71,73}.txt` in scratch), including `bodies_under_low_roofs_and_hanging_blocks_stay_clear_and_none_hangs`, `a_walk_on_calm_ground_stops_only_at_a_facet_past_the_limit`, `rough_falls_in_parts_mostly_agree_within_a_centimetre` (873,504 and 873,248 of 960,000 within 1 cm), and `small_bodies_on_roofed_creases_never_invert_or_overlift_feet` (4,320 runs, feet up at most 1,024 units). No overlap, no rise without footing, no read past reach, no inverted box, no look/fall disagreement.
- *Walks in pairs on the twelve already-used seeds* (`1, 7, 11, 23, 31, 47, 2, 3, 5, 13, 17, 19`, 38,400 walks, assertions on; `37, 41, 43, 53, 59, 61` unrun; `U-DTHOFXEEUHXOL5IO-step4a-pairs.txt`): today's step beside 4a: way 342,358 / 342,336 m; half a metre or more further 184, behind 243; for good where the other gets on [47, 69] (player [26, 51], zombie_1 [21, 18]); before a cube or cut alone [12, 2] (player [9, 0], zombie_1 [3, 2]); before neither [4, 0]; shut in [610, 605], in doubt [0, 0], held fast [0, 0].
- *Added test-seconds:* 0.51 s across the 19 added/unignored tests in serial nextest (`-j 1`).

**Step 4b as built** (`2f2ac6831`, `fbc3f7ebb`, `28d273fde`, `movement/facets/{cells,depth,reach,step,step_tests,sweep}.rs`, `server/tests/world.rs`).

- *Section 12's 13 rows for 4b:* all pass, and every named fault (15 in all) was first seen red individually (`cells::tests`, `step_tests.rs`). Two `reach_tests` (`a_jump_is_asked_from_each_layer_up_to_its_apex`, `a_state_on_the_ground_brings_no_rise_to_read_past_its_room_with`) were raised to two-voxel blocks as PLAN.md names.
- *Full tables by hand* across `player`, `bogling`, `gorehorn`, `zombie_1` (`U-DTHOFXEEUHXOL5IO-step4b-{ones,lines}-{rough,calm}.{txt,err}` in scratch), range over the four kinds beside the trial's (DESIGN.md, section 3):

| 4b (trial) | under 12° | 12–28° | over 28° |
|---|---|---|---|
| one block stood on, rough | 100 % (100 %) | 99.93–99.94 % (99.9 %) | 97.48–97.56 % (97.5–97.6 %) |
| one block stood on, calm | 100 % (100 %) | 100 % (100 %) | 98.79–98.93 % (98.8–98.9 %) |
| two blocks stood on, both | 0 % (0) | 0 % (0) | 0 % (0) |
| two blocks, lower gone, both | 0 % (0) | 0 % (0) | 0 % (0) |
| row of ones, slid along, rough | 100 % (100 %) | 100 % (100 %) | 99.43–100 % (99.4–100 %) |
| row of ones, slid along, calm | 100 % (100 %) | 100 % (100 %) | 100 % (100 %) |
| row of twos, rough | 0.35–0.69 % (0.3–0.7 %) | 1.14–6.01 % (1.1–6.0 %) | 8.11–10.10 % (8.1–10.1 %) |
| row of twos, calm | 0–0.35 % (0–0.4 %) | 0–2.25 % (0–2.3 %) | 3.29–5.57 % (3.3–5.6 %) |
| hole one deep left, rough | 99.57–99.83 % (99.6–99.8 %) | 98.67–99.19 % (98.7–99.2 %) | 80.69–85.82 % (80.7–85.3 %) |
| hole one deep left, calm | 99.92–100 % (99.9–100 %) | 99.84–99.89 % (99.8–99.9 %) | 89.03–90.98 % (89.0–90.5 %) |
| hole two deep left, rough | 5.54–7.27 % (5.5–7.3 %) | 9.47–12.93 % (9.5–12.9 %) | 23.08–25.57 % (23.1–25.6 %) |
| hole two deep left, calm | 0.25–0.68 % (0.3–0.7 %) | 6.04–9.21 % (6.0–9.2 %) | 22.78–26.76 % (22.8–26.8 %) |

  - *Invariants across all runs:* 0 steps from level 0 or below onto level 2, 0 level disagreements between the step and independent voxel/field checks, 0 reads past reach, 0 overlaps after any step. Unmade fixtures: 21/case in rough `ones`, 6/case in calm `ones`, 0/case in `lines`.
  - *Slope lifts onto level 2:* 2 in all (both in rough `ones` 1-high, both `<= 62.5 mm` along the slope onto flush tops): `bogling` 38,182 units (36.41 mm) from `[75916902, -9999654, 231746711]` to `[75916902, -9961472, 231703838]`; `zombie_1` 45,589 units (43.48 mm) from `[75916902, -10007061, 231787721]` to `[75916902, -9961472, 231732730]`.
  - *Every single-block miss under 28°* (0 on calm; 3 approaches × 4 kinds = 12 on rough, ONLY hanging blocks A and B, accepted as criterion 2's exception by the owner on 2026-12-25, 0 others):
    - **Block B** `[118, -28, 313]` from `(-1, 0)`: placed against `[117, -28, 313]` face `[1, 0, 0]` (`sliver=false`), column filled middles `[y=-31:#- y=-30:#- y=-29:.- y=-28:.W y=-27:.- y=-26:.-]`, bore `Facet([-869, -1092, -15], 38.5°)`, blocked by `Cube([6, 4, 9])`, block lean 25.5°, body lean 22.3–23.0°, refused `High` (rise ~1.27 m > 1.0 m), last 5 ticks standing at `[59.8..60.0, -14.773..-14.77, 156.75]`.
    - **Block A** `[-127, 20, 437]` from `(-1, 0)`: placed against `[-127, 20, 438]` face `[0, 0, -1]` (`sliver=false`), column filled middles `[y=17:#- y=18:#- y=19:.- y=20:.W y=21:.- y=22:.-]`, bore `Facet([482, -741, 214], 35.4°)`, blocked by `Cube([1, 4, 5])`, block lean 24.4°, body lean 23.5–23.6°, refused `Count(0, 2, 86,320..419,713)` (rise 0.08–0.40 m), last 5 ticks standing at `[-62.7..-62.5, 10.1..10.418, 218.75]`.
    - **Block A** `[-127, 20, 437]` from `(0, 1)`: same block, placement, column and `Cube([1, 4, 5])`, bore `Facet([482, -1354, 214], 21.3°)`, block lean 24.4°, body lean 24.9–25.3°, refused `Count(0, 2, 688,854..763,508)` (rise 0.66–0.73 m), last 5 ticks standing at `[-63.25, 9.772..9.843, 218.0..218.2]`.
- *Sweeps at p99 by `facet_step::bench`* (`MORK_FACET_PASSES=1`, `U-DTHOFXEEUHXOL5IO-step4b-bench.txt`), 4a (no stand-in) / 4b (real step up, no stand-in; stops on patches: 93 step / 1,048 replay, untouched 80 / 880):

| 4a / 4b | rough | rough strewn | calm | calm strewn | gully | pressed |
|---|---|---|---|---|---|---|
| a player's step | 76 / **76** | 75 / **86** | 75 / **75** | 72 / **78** | 772 / **772** | 4 / **4** |
| a replay of 12 | 861 / **861** | 845 / **963** | 808 / **808** | 776 / **835** | 7,248 / **5,200** | 45 / **48** |
| a hunter's turn | 45 / **45** | 47 / **52** | 45 / **45** | 40 / **44** | 772 / **772** | 9 / **10** |

  - Untouched patches report `step up 0.0/0/0` and `level asks 0.0/0/0`; strewn replays report `step up` 15.7/108/120 (rough) and 19.4/120/129 (calm), `level asks` 9.3/102/168 (rough) and 11.7/168/216 (calm).
  - *Reference-machine run at `3d154cb6b`* (rob1, performance governor, quiet — 0.3 % other CPU, `/opt/coding/share/mork/facet-body/step4b-rob1.txt`), 10,000 of each, p99 (long replays 64 bodies × 5 runs, fastest-of-5):

| `3d154cb6b` on rob1 | rough | rough strewn | calm | calm strewn | gully | pressed | limit | verdict |
|---|---|---|---|---|---|---|---|---|
| 256 hunters over today's, ms | 0.609 | 0.837 | 0.564 | 0.727 | 53.46 | −0.096 | 1.3 | within |
| a replay of 12, µs | 226.0 | 377.2 | 215.2 | 323.3 | 1,744.1 | 19.1 | 500 | within (< 420 forecast) |
| a player's step, µs | 25.6 | 38.8 | 25.2 | 33.3 | 289.8 | 3.6 | 50 | within (< 41 forecast) |
| long replays (5,200 sweeps, unbounded inputs), max fastest-of-5, µs | 1,531.0 | **3,862.9** | 1,603.7 | **3,622.3** | 1,768.7 | — | 3,000 | **over** (15 of 128 strewn > 3 ms) |
| long replays whole steps, min/p50/max | 137/536/697 | 133/601/1,105 | 260/472/769 | 162/692/1,119 | 8/8/9 | — | — | — |

    - On strewn ground 15 of 128 unbounded long replays exceeded 3 ms (6 on `rough strewn`, max `3,862.9 µs` at body 6; 9 on `calm strewn`, max `3,622.3 µs` at body 38), with up to 1,105–1,119 whole steps; on untouched ground and in the gully none exceeded 1.8 ms (p50 `1,294.8 / 1,306.0 / 1,493.0 µs`). The bench now also prints per-replay whole steps, a linear fit (slope vs whole steps) laid through the 320 equal-sweep replays, and a second `REPLAY_RING`-bounded pass (`<= 512` steps or 5,200 sweeps, whichever comes first, held to 3 ms) for the follow-up reference run. That slope is an estimate rather than an isolated per-step measurement — the sweep mix changes along each walk, so attributing it to cell gathering is a guess: on gpc21 (`MORK_FACET_PASSES=64`, `U-DTHOFXEEUHXOL5IO-step4b-fixes-bench.txt`) the fitted slope was `0.82 µs/step` across all 320 replays, `-0.22 µs/step` (negative) on untouched rough ground, `0.16 µs/step` on untouched calm ground, and `1.15–1.18 µs/step` on strewn ground (on rob1 at `9a7b2e7e3`, `step4b-fixes-rob1.txt`: `1.26 µs/step` overall, `0.21` rough, `0.36` calm, `1.86–1.97` strewn); ring-bounded greatest fastest-of-5 was `1,532.7 µs` on gpc21 and `2,352.6 µs` on rob1 (`calm strewn` body 18, 478 steps / 5,200 sweeps). Reference-machine command: `mise run deploy U-DTHOFXEEUHXOL5IO world --ignored --exact facet_step::bench`.
- *Post-fixes re-runs* (`U-DTHOFXEEUHXOL5IO-step4b-fixes-*` in scratch): full tables across all four kinds (`ones` and `lines` on both fields), all 18 `facet_step::bench` sweep-count rows, and all 12-seed pairs rows matched the first 4b run identically.
- *All facet tests at 300 times, seeds 71 and 73, assertions on:* `113 passed; 0 failed; 1 ignored` on both seeds (`131.58 s` and `131.95 s`; `U-DTHOFXEEUHXOL5IO-step4b-fixes-300x-{71,73}.txt`; grew from 110 after adding the vertical-seam, validated 1 m body, and `REPLAY_RING`-bounded replay tests).
- *Walks in pairs on the twelve already-used seeds* (`1, 7, 11, 23, 31, 47, 2, 3, 5, 13, 17, 19`, 38,400 walks, assertions on; `37, 41, 43, 53, 59, 61` unrun; `U-DTHOFXEEUHXOL5IO-step4b-fixes-pairs.txt`): today's step beside 4b: way `340,194 / 371,281 m` (+31,087 m; untouched rows identical to 4a; strewn rows +18.0 to +25.5 %); half a metre or more further 7,472, behind 504; held up `[14,941, 12,159]`, only in step's 317; for good where the other gets on `[3,489, 94]` (player `[1,878, 75]`, zombie_1 `[1,611, 19]`), before a cube or cut alone `[2,810, 0]`, before neither `[23, 1]` (the step's 1 is seed 7 `rough strewn zombie_1`, the mid-air jump case PLAN.md 4d already notes); shut in `[396, 315]`, in doubt `[185, 0]` (today's 185 are 1-deep holes 4b walks out of), held fast `[0, 0]`.
- *Added test-seconds:* 0.19 s across the 21 newly added tests in serial `cargo test -- --test-threads=1` (0.15 s across 20 core tests + 0.04 s for 1 server test; 0.36 s on an earlier loaded run; within the ~0.7 test-seconds budget).

**Step 4c as built** (`25e07ceb9`, `e57c38b3a`, `4f1f61188`, `movement/facets/{mod,reach_tests,step,step_tests,cap_tests}.rs`, `server/tests/world.rs`; `core/src/movement.rs` untouched).

- *Part 1 (4b fixes-check follow-up, `25e07ceb9`):*
  - Kept patch table (`both_patches_step_single_blocks_and_never_step_onto_two`) accounts for every dropped start by named kind and verifies steepness directly from the field rather than the step's own refusal:
    - `rough` (256 dropped): single `started_above=50, stood_on=206, held_known=0, held_steep=0`; two `started_above=9, stood_on=0, held_wall=247, held_steep=0`.
    - `calm` (224 dropped): single `started_above=21, stood_on=203, held_known=0, held_steep=0`; two `started_above=0, stood_on=0, held_wall=224, held_steep=0`.
  - Both required faults seen red: stopping 0.3 m short before the block (`unexplained single-block miss ... gap=0.300m`) and `bears` answering false for a level block (`unexplained single-block miss ... gap=0.000m`).
  - Real-field Block A high-side jump (`U-DTHOFXEEUHXOL5IO-step4c-block-a-jumps.txt`): holding forward vaults +0.800 m over top and lands past; releasing forward over A lands and stands on A (`aimed_on=true`).
  - Tightened DESIGN.md and STATE.md wording (1-jump vs repeated jumps, 512 bound vs ~30 expected, OLS fit vs gathering guess).
- *Section 12's 5 rows for 4c (`cap_tests.rs`, literal `CAP = 384`):* every named fault first seen red alone:
  - Row 1 (`a_capped_tick_keeps_speed_and_parts_and_ends_clear_and_settled`): grounded gully tick hits `>= 384` and `<= 800`, keeps parts and `velocity[0] == 9.0`, `ended == 0`, clear & grounded, `jump_clears == false`, `jump == 0`; falling 89.96° slot hits cap, clear, lower, ungrounded, `<= 800`. Faults red: way left taken for stopped (`capped tick asked for a jump (left: 2, right: 0)`); speed dropped on cap (`left: 0.0, right: 9.0`).
  - Row 2 (`a_capped_walk_up_the_gully_exits_through_a_side_opening`): all 5 headings (`14_000..=6_000`, 13°–57° off gully line) exit past `z > 5.0` with capped ticks `<= 800`, 0 overlaps/rises/outside. Fault red (count kept across ticks): `yaw 14000: never exited through side opening`.
  - Row 3 (`capped_and_uncapped_patch_walks_agree_every_tick_and_stay_below_cap`): pinned `calm strewn` player (`seed=23, walk=344, yaw=46757`, 360 sweeps / 19 looks at tick 15) plus `2 * scale()` random walks across all 4 patch grounds × player and `zombie_1` match bit-for-bit, all `< 384`. Faults red: `cells::CAP = 256` (`260 != 360` at tick 15); uncounted look (`117 != 123` at tick 14).
  - Row 4 (`held_gully_walk_gets_at_least_half_as_far_with_the_cap`): `#[ignore]` pending owner call; verified red on plain 384 (`0.036 m` in 30 s vs `28.066 m` without cap).
  - Row 5 (`step_counter_matches_watch_over_every_walk`): exact match across `step`, `jump_clears`, `step_jumping`, and `replay` on rough untouched, calm strewn, and capped gully (`looks > 0`). Fault red (uncounted look): `left: 37, right: 38`.
  - Overshoot ceiling: `<= 800` sweeps (`+416` past 384: `<= 383` before crossing + `<= 72` in-flight + `<= 345` settling at any tick rate; `<= 659` / `+275` at 30 Hz), asserted on every tick; max observed `469` (`+85`).
- *Held gully walk (seed 11, zombie_1, walk 30, yaw 13124; real start `[5.1215, 5.62151, 2.0]`):* plain 384 cap moves `0.036 m` in 30 s (`0.032 m` in 4 s) vs `28.066 m` (`3.707 m` in 4 s) without the cap. Two rules tried and removed after missing their disproof bars:
  - Idea 1 (drop reversed round-1 axis past `CAP / 2`): `0.041 m` in 30 s (`0.033 m` in 4 s); parted `1/19,200` patch walks under cap (`calm strewn` player seed 11 walk 20 tick 80, 243 vs 260 sweeps) and `33/9,600` dug walks (`29` under cap, 0 behind); gully `718/720` parted, `1` behind.
  - Narrowed corner rule (`grows[0]*wall[0] + grows[2]*wall[2] <= 0` in `round == 1`, `U-DTHOFXEEUHXOL5IO-step4c-option-a-narrowed.txt`): (1) FAIL walk 30 `5.127 m` in 30 s (`< 14.033 m`; uncapped+rule `28.066 m`); (2) PASS patches capped vs uncapped `0/19,200` parted; (3) PASS uncapped rule vs baseline patches `0` spoke ticks / `0` parted / `0` behind, dug `407` spoke ticks (`392` rough, `15` calm) / `14` parted (`12` rough, `2` calm) / `0` behind; (4) FAIL gully `3/720` behind (`> 1`: seed 1 walk 1 `0.164 vs 1.159 m` held; seed 11 walk 30 `0.684 vs 3.707 m`; seed 23 walk 38 `1.199 vs 1.833 m`); (5) PASS 0 brief stops (max `469`). Pinched tick-120 start `[5.155649, 5.6571417, 1.9985075]`, `vel=[2.855, 0, 0.922]` (30 s, not held): cap+rule `0.004 m`, uncap+rule `0.793 m`, uncap+base `0.008 m`.
- *Capped vs uncapped walks by hand* (`MORK_CAPPED_SEEDS=1,7,11,23,31,47`, `--release`, `U-DTHOFXEEUHXOL5IO-step4c-compared.txt`, 0 overlaps/rises/outside/mismatches/overshoots):

| ground | walks | ticks | ticks ≥ 384 | max uncap / cap | parted | behind | held |
|---|---|---|---|---|---|---|---|
| rough | 4,800 | 495,566 | 0 | 204 / 204 | 0 | 0 | 0 |
| rough strewn | 4,800 | 523,289 | 0 | 359 / 359 | 0 | 0 | 0 |
| calm | 4,800 | 503,446 | 0 | 189 / 189 | 0 | 0 | 0 |
| calm strewn | 4,800 | 524,648 | 0 | 362 / 362 | 0 | 0 | 0 |
| rough dug | 4,800 | 541,591 | 10 | 592 / 424 | 3 | 0 | 0 |
| calm dug | 4,800 | 540,025 | 11 | 535 / 423 | 0 | 0 | 0 |
| gully | 720 | 86,400 | 85,332 | 6,094 / 469 | 718 | 1 | 1 |

  - Combined: patches `0/19,200` parted (`0` behind); dug `3/9,600` parted (`0` behind, `0` held); gully `718/720` parted (`1` behind: seed 11 zombie_1 walk 30).
- *All facet tests at 300 times, seeds 71 and 73, debug assertions on* (`U-DTHOFXEEUHXOL5IO-step4c-300x-{71,73}.txt`): **`117 passed; 0 failed; 3 ignored`** on both (`232.01 s` and `183.62 s`; 3 ignored = `pairs`, `capped_walks_compared`, `held_gully_walk_gets_at_least_half_as_far_with_the_cap`).
- *Sweeps at p99 by `facet_step::bench`* (`MORK_FACET_PASSES=64`, `--release`, `U-DTHOFXEEUHXOL5IO-step4c-bench.txt`), 4b / 4c:

| 4b / 4c | rough | rough strewn | calm | calm strewn | gully | pressed |
|---|---|---|---|---|---|---|
| a player's step | 76 / **76** | 86 / **86** | 75 / **75** | 78 / **78** | 772 / **388** | 4 / **4** |
| a replay of 12 | 861 / **861** | 963 / **963** | 808 / **808** | 835 / **835** | 5,200 / **4,656** | 48 / **48** |
| a hunter's turn | 45 / **45** | 52 / **52** | 45 / **45** | 44 / **44** | 772 / **388** | 10 / **10** |

  - All four patches and `pressed` match 4b to the last sweep. In the gully, mean/p99/most are `386.5/388/388` (step and hunter) and `4,638.0/4,656/4,656` (replay of 12); long replays fit `13/13/13` whole steps (min/p50/max, up from `8/8/9` in 4b; all 64 ended by sweeps in both unbounded and ring-bounded passes). Reference-machine run is the lead's after review.
- *Added test-seconds:* `0.15 s` across the 4 active tests in `cap_tests::` (`--test-threads=1`, debug; within the `~0.5` test-seconds budget).

**Step 4c fixes & owner probe** (`3fb4b517e`, `1aae32b19`, `0b8bb42d6`, `movement/facets/{step,cap_tests,step_tests}.rs`; `core/src/movement.rs` untouched).

- *Fixes 1–5:*
  - Fix 1 (`step.rs` `legs`, `a_capped_walk_that_goes_loose_starts_no_second_leg`): walking ticks stop before starting a second leg once `over()` is set, including the loose straight leg (`-1` sweep on the grounded-to-loose ceiling); rising jumps stay unchanged. Seen red before fix (`z=2.1999998 vz=0 jump_clears=true ended=1`), green after (`dz=0 vz=3.535534 jump_clears=false ended=0`).
  - Fix 2 (`step.rs`, `cap_tests.rs`): derived and asserted 30 Hz ceilings (`MAX_CAPPED_FALL = 458`, `MAX_CAPPED_STEP_30HZ = 730` unedited, `799` universal; jump probes `383 + 71 + 3*(apex_layers + 1)` and 30 Hz `step_jumping` `730 + 3*(apex_layers + 1) + 71` apart); added `a_capped_30hz_walk_that_goes_loose_takes_the_fallback` (`fall_runs == 2`, `end_y < first_fall_y`, settling `<= 277`, total `<= 730`).
  - Fix 3 (`step_tests.rs`): walked high starts above block top, separating `stayed_above` from starts descending below `top_y` (18 rough single, 6 rough two, 10 calm single, 0 calm two) and pinning exact kind-by-kind counts (`[player, gorehorn, zombie_1, bogling]`: rough single `64/7/57/0/0`, `64/11/53/0/0`, `64/7/57/0/0`, `64/7/57/0/0`; rough two `64/0/0/64/0`, `64/1/0/63/0` ×3; calm single `56/2/54/0/0`, `56/5/51/0/0`, `56/2/54/0/0` ×2; calm two `56/0/0/56/0` ×4). Seen red with a stop below the top after a high start.
  - Fix 4 (`cap_tests.rs`): asked `jump_clears` independently (with counter, reach and `clears_bound`) for both `player` and `zombie_1`, capped and uncapped, before the steps. Re-run of all 6 seeds (`1,7,11,23,31,47`, `--release`, `U-DTHOFXEEUHXOL5IO-step4c-fixes-compared.txt`) matches 4c identically: patches `0/19,200` parted (`max 362`), dug `3/9,600` parted (`0` behind, `0` held, `max 592/424`), gully `718/720` parted (`1` behind/held: seed 11 `zombie_1` walk 30, `max 6,094/469`), 0 mismatches/overshoots.
  - Fix 5 (`step.rs` `walk`): removed the redundant `&& !self.over()` guard before `step_up`.
- *Owner probe (`gully_held_probe` in `cap_tests.rs`, `--release`, 0 cuts, `39.26 s`, raw output `/opt/coding/share/mork/facet-body/step4c-held-probe.txt`):* `player` and `zombie_1` at own size across 12 gullies (sides 30/45/60°, lines 0/15/30/45°) × 7 spares (`1.5, 5, 10, 20, 50, 100, 200 mm`) × 2 cells × 64 headings (`21,504` walks; 0 overlaps/outside/overshoots).
  - *Excluded:* `s=45° l=45°` cannot stand in open sky (`open=0/14`; idle `piece` ping-pongs downhill between 54.7° walls); `1.5 mm` wedges it to stand (`0/256` held); all `12` rows at `>= 5 mm` (`1,536` walks) excluded. All other 11 grounds (`154` rows) stand in open sky and under every roof.
  - *Standing rows (`19,968` walks):* by spare (`held_4s / walks`, walkable, `held_30s`): `1.5 mm: 4/3072` (`1148`, 30s `0`), `5 mm: 3/2816` (`1046`, `0`), `10 mm: 1/2816` (`1053`, `0`), `20 mm: 2/2816` (`1056`, `0`), `50 mm: 2/2816` (`1092`, `0`), `100 mm: 2/2816` (`1147`, `0`), `200 mm: 1/2816` (`1224`, `1`). By ground: `s=60° l=15°` `<10 mm 3/512` (`211` walkable), `>=10 mm 8/1280` (`602`, all `player`, `1` still held at 30 s: `200 mm` yaw `48128`, `10.000 m` vs `146.308 m`, `360 mm` clear headroom over a 2 m cell floor wave between 60° walls); `s=60° l=45°` `<10 mm 4/512` (`369`, all `zombie_1`, `0` at 30 s), `>=10 mm 0/1280` (`900`); all 10 other standing grounds `0`.
  - *Pre-registered verdict:* **DISPROVED** (`>= 10 mm`: `8/14,080` held, `1` at 30 s vs threshold `0`; `< 10 mm`: `7/5,888` = `0.119%` all / `0.319%` walkable, `0` at 30 s vs `<= 1%`). Follow-up on 10 held walks across both affected grounds: all 10 free on a `0.5°–2.5°` turn (`0.5°–1.5°` to at least one side); `7/10` get on under `±2° @ 2 Hz` sway (including the `200 mm` 30 s case; the other 3 also stop uncapped by 30 s). Note: 2 m grid discretization kept calibrated minimum headroom above target on 4 sloped-line rows (`44–319 mm` floors).
- *All facet tests at 300 times, seeds 71 and 73, debug assertions on* (`U-DTHOFXEEUHXOL5IO-step4c-fixes-300x-{71,73}.txt`): **`119 passed; 0 failed; 4 ignored`** on both (`181.96 s` and `173.85 s`).
- *`facet_step::bench` at p99* (`MORK_FACET_PASSES=64`, `--release`, `U-DTHOFXEEUHXOL5IO-step4c-fixes-bench.txt`): every patch and `pressed` row matches 4b/4c to the last sweep (`76/86/75/78/4` step, `861/963/808/835/48` replay of 12, `45/52/45/44/10` hunter); gully stays `388`/`4,656`/`388` with `13/13/13` whole steps in long replays.

**Step 5 as built** (`e857a1f1e`, `94aded9d5`, `fad166dc8`, `8f35ecf0d`, and final docs/caller-table commit; `movement/facets/{climb,flight,questions,reach,step,depth,mod}.rs`, `{climb,flight,questions}_tests.rs`; `core/src/movement.rs`, `server/tests/world.rs`, and all pre-existing facet tests untouched).

- *Tests (10 new, `0.02 s` total in serial `cargo test -- --test-threads=1`, well under the `0.3 s` budget; `U-DTHOFXEEUHXOL5IO-step5-times.txt`):* every test first seen red on its named fault alone:
  - `climb_tests` (4 tests, `0.01 s`): `climb_over_facet_to_cube_seam_and_out_at_top` (red on pull snagging 22° facet before `climb_pull`, and on `RunTops::ACTIVE = false` staying in `Climb` at `y = 5.0`); `ladder_in_two_voxel_shaft_with_hatch_and_all_exits` (red on `RunTops::ACTIVE = false` failing hatch step-off at `y = 6.0`); `reach_on_ladders_and_ladder_ray` (red with ray check omitted from `walks_on_facets`); `climbing_moves_at_least_speed` (red with `least_speed` lowered to 1 unit/tick).
  - `flight_tests` (3 tests, `0.00 s`): `flier_against_steep_facet_and_under_roof_never_overlaps_and_falls_on_loss` (red with Y sweep skipped under sloping roof); `noclip_passes_through_facets_reads_no_cells_and_clamps_world_height` (red with `MIN_Y..MAX_Y` clamp omitted); `reach_over_mode_changes_and_least_flight_speeds` (red with `least_speed` lowered to 1 unit/tick).
  - `questions_tests` (3 tests, `0.01 s`): `clear_and_borne_bodies_stay_in_the_next_step` (red with `rests` ignoring bearing: random clear body fell on next step); `stand_finds_highest_bearing_clear_place_and_agrees_with_step` (red with `rests_on` omitted in `stand`: accepted 60° slope); `mode_size_bearing_and_helper_questions` (red with `stepping_mode` ignoring `FlyThrough` overlap).
- *Play differences from main noted for the owner:* no 1 mm `SKIN` (touching does not overlap; zero-spare cavities fit); pulling onto a ladder from a gentle walkable facet slope (≤50°) climbs the facet up to `PART` per tick instead of snagging (and `climb_by` is clamped so it never overshoots `top`); descending a ladder onto a >50° facet stops without marking `grounded`; `held_to_speeds` holds sideways speed to `fastest_across.max(terminal_speed / 2.0)` to preserve slide speeds; landing faster than walk speed still brakes immediately (DESIGN.md §7); `stand` takes `y_voxels: Range<i32>` and refuses steep (>50°) ground and unheld chunks.
- *All facet tests at 300 times, seed 71, debug assertions on* (`U-DTHOFXEEUHXOL5IO-step5-300x-71.txt`): **`130 passed; 0 failed; 4 ignored`** (`170.08 s`).
- Census on generated and dug ground, 5 seeds, player, zombie, bogling and gorehorn at 30 and 60 Hz, 247 million ticks: sweeps a tick p50 7, p99 38, worst 475; 384 ticks reached the cap of 384, none of them held a body that would have walked on without it (2026-12-28, `/opt/coding/share/mork/facet-body/held-walks.md`).
- Step 4d: 19,200 paired walks, none held fast; stopped for good where the other gets on 1,773 today against 40; 185,682 m walked against 169,691. All facet tests at 300 times on seeds 71 and 73: 174 passed each (e22506d6f).

**Walks beside an open way, 2026-12-28** (`facet-body/held-walks.md` and `slide.md` on the shelf; the census is 1.31 million walks on the game's own ground, 134 million ticks on foot):

| | before the cure | with it |
|---|---|---|
| held 5 s with a way open at an angle | 989 | 365 |
| held 60 s with one | 847 | 305 |
| the recorded cases that walk on after 1 s | 4 of 670 | 570 of 670 |
| held in all | 65,434 | 65,254 |
| walks of the pair that only the other step holds | 2,278 | 2,095 |
| the most a tick climbs past the limit | 2.45 cm, six ticks over 1 cm | 1.03 cm, one tick over 1 cm |

Sweeps a step stay as they were: 7.9 at the mean, 37 at p99, 493 at the worst. The two ceilings rise by 2 or 3, to 733 and 801. The pinned digest moved once, to 3453574043081430388. At 377723a80 all 3,380 Rust tests pass on both views, with check and analysis.

The probe of made-up gullies under a roof (`gully_held_probe`, by hand at 8dbc212a9, `facet-body/slide-held-probe.txt` on the shelf), before the cure and with it: held 4 s with 10 mm or more to spare 8 and 5 of 14,080, with less 7 and 13 of 5,888; held all 30 s 1 and 0, 0 and 8. All 18 lie between sides of 60 degrees, and each of the 10 looked at came free at a turn of half a degree to 6.5.

The gully of the bench's seed 11 (`held_gully_walk_gets_at_least_half_as_far_with_the_cap`, ignored) now gets 9.508 m in 30 s with the cap and 19.358 m without it; before the cure it was 0.036 m and 28.066 m.

**Step 7, the finished step on the reference machine** (9435eb36a, rob1, performance governor, other processes 0.0 %; `facet-body/step7-rob1.txt` on the shelf), `facet_step::bench`, 10,000 of each, p99, thread CPU:

| | rough | rough strewn | calm | calm strewn | pressed | limit |
|---|---|---|---|---|---|---|
| 256 hunters over today's, ms | 0.615 | 0.807 | 0.638 | 0.787 | −0.086 | 1.3 |
| a replay of 12, µs | 215.9 | 317.6 | 194.6 | 300.1 | 20.3 | 500 |
| a player's step, µs | 24.0 | 34.5 | 22.4 | 31.5 | 3.6 | 50 |
| the longest replay a client may make, µs | 1,484 | 2,310 | 1,502 | 2,339 | | 3,000 |

All within. The gully under a roof is held to no limit: 28.8 ms, 1,657 µs and 166.7 µs, where 53.3 ms, 1,750 µs and 265 µs were taken before the cap. A step there takes 386 sweeps, so it is also what a tick costs that pushes at a steep bank up to the cap; 64,021 of the census' 134 million ticks reach it. No bank was timed by itself.

**The step with the cure is the same on Windows** (CI run 52289125933 on 8dbc212a9, all jobs green, 2026-12-28): `movement::facets::pinned_tests::the_facet_step_is_pinned_across_builds ... ok` in the job `windows-run`, against the digest that the Linux build gives.
- The whole tick with a full siege at steep ground (`siege_ground::bench`, reference machine, 2026-12-28, 462c868b6; the rule was written before the runs): p99 of 256 hunters and one player at most 7.62 ms of 8, both runs of each of seven fields, each tick scaled up for hunters that strayed. A face straight across took 8.63 before the door search asked first for what bars the way. The bank rose from 7.11 to 7.62 with the same work done; the cause isn't known. Figures: `new-ground/before-main.md` and `new-ground/timing/siege-steep.txt` on the shelf.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a box meets facets by exact sweeps in whole numbers, one axis at a time, on a grid of 2⁻²⁰ m, and there is no skin (once PLAN.md's step 1 holds) → recorded as D-J3CV5RMLEPKLVQIS
- [x] decision: a step up on natural ground counts naturally filled voxels built above or dug below it, not height, for a kind whose step_height is a voxel or more; a block hanging over open air counts as two and is not walked up (owner, sheet hanging-blocks, 2026-12-25; blocks A and B are criterion 2's accepted exception); changes D-4DJW22T654YXHX4K (once step 4 holds) → recorded as D-MFMGBNQYWUHHQKIB; D-4DJW22T654YXHX4K and D-BBQJOQ6UQIO44Q34 amended
- [x] decision: a body is borne where the way it would slide is no steeper than the limit, so a gentle gully between steep sides is ground; one question of place and ground, with no speed or tick in it, for standing, jumping and promotion alike (once step 2 holds) → recorded as D-6ADMZFXJIZQU42TI
- [x] decision: a walk rises no faster than the limit, with at most 1/8 m more over any stretch, and what is steeper is a wall to who walks and a slide to who falls, with no jump from it (once step 2 holds) → recorded in D-6ADMZFXJIZQU42TI
- [x] decision: natural ground met from outside of it, through what was dug away in front, is told as a cut, and what was not gathered is a face of its own, so that a caller can tell "nothing there" from "not known" (once PLAN.md's step 1 holds) → recorded in D-J3CV5RMLEPKLVQIS
- [x] learning: code for the rare case slows the common one even when it never runs, by where the compiler puts it: a mask for marked cells made untouched ground 7 % slower until the voxels' walk was a function of its own → recorded as L-6H77K7CBFMKWG2O7
- [x] learning: a test that makes its state anew for every case cannot see what lingers in state that is used again; cells whose kept planes were not remade passed ten tests until the comparison gathered into the same ones again and again → recorded as L-TYWI5662N5I7IFMG
- [x] learning: a bench of the server by hand needs MORK_CONTENT, and in a fresh worktree on a loaded host the builds alone can use up a ten-minute limit on the suite → dropped: L-5VA4VG3NYQBTN3RW has the content, and the rest is about one busy host
- [x] learning: a linear depth in a cell cut into six tetrahedra along its diagonal is greatest, on a box clipped to one of them, at a point made of the box's own bounds, so the overlap is exact in whole numbers → recorded in D-J3CV5RMLEPKLVQIS, as a reason
- [x] learning: a body that walks downhill has to be put down after each axis' leg; put down once a tick, it hangs a hair above the ground in the second leg and does not know what it stands on → dropped: the code shows it (`follow` in core/src/movement/facets/step.rs)
- [x] learning: what a sweep returns names the cell it met, which at a cell's border is not the voxel that was dug; ask a floor's level of the voxels under the feet → recorded in D-MFMGBNQYWUHHQKIB, as a consequence
- [x] learning: the highest ground under a box rises no faster than the steepest facet under it, so where all of it bears and nothing is cut the limit's own tangent is always lift enough; the converse fails, as a walk within it may have crossed a narrow steep facet → dropped as a learning: said at `climb` in core/src/movement/facets/step.rs, and why the way is measured is in D-6ADMZFXJIZQU42TI
- [x] learning: a table of walks counts nothing until success is read from what the feet touch; "at the right height" passed bodies that stood beside the block. Nor does it count approaches until contact is read from the step's own sweep and not from a probe after it → recorded in L-VH37JMQ6XB7JGBJ2
- [x] learning: a fault put in together with another proves only the test that caught it; the fall onto one voxel stayed green with its own, as the body still overlapped the voxel where it ended → added to L-47SSAV2HZOWR7GQS
- [x] decision: speed turned along a steep face is not cut to the face's line, as each axis gains speed by itself and would never regain the walk's share (step 2) → recorded in D-6ADMZFXJIZQU42TI
- [x] learning: a long random run finds what the suite's size does not: a rescaled turn took more sideways than the fall had left only after hundreds of walks → recorded in L-VH37JMQ6XB7JGBJ2
- [x] learning: a bound read only from what the code reports of itself passes what it does not report; the limit of a climb held over every lift while a turned speed threw a body 2 m up → recorded in L-VH37JMQ6XB7JGBJ2
- [x] perf: a turn of 15 pieces on facets is many times the sweeps the hunters' limit was written for; done: a leg stops crawling, the same place is not asked twice, the jump is answered out of the walk; not done: longer parts; not measured on the reference machine: time → no record: timed on the reference machine since: 256 hunters cost 0.615 to 0.807 ms at p99 over the older step, of 1.3 allowed (step 7, 9435eb36a); a tick's sweeps are capped, and what the cap leaves is B-PBPNAPI6NS5TVLIL
- [x] backlog: prediction's `crowded` goes by a kind's highest speed, which leaves falls out; on facets a fall goes sideways by up to half its speed (slice/faceted-ground) → done in 40909fc86 (`crowded_faceted` in core/src/predict/view.rs)
- [x] backlog: a placed block makes the ground under it whole, which can rise into somebody's feet; the judge has to ask of every voxel an act makes whole (slice/faceted-ground) → done in 427af9b3b (`plan_place_faceted` in core/src/build.rs, with its test)
- [x] backlog: prediction's table keeps one voxel for each build, and an act on facets marks up to seven, to be laid over all together or not at all (slice/faceted-ground) → done in 6b82c6e31 (`MAX_EDIT_VOXELS` in core/src/predict/builds.rs); a dig over two chunks is left, in B-OHDLSFAXTGKUKSHJ
- [x] backlog: the easing of a step (D-BWD3ZZNLOFHRNKOO) takes a rise above a step for a teleport; the counted step rises up to two voxels (slice/faceted-ground) → done in 6b82c6e31 (`teleported` in capi/src/remotes.rs); D-BWD3ZZNLOFHRNKOO amended
- [x] learning: a box as wide as a player's walks over a one-voxel dig unchanged, so an agreement test over edits has to show that each edit changes the walk → recorded in L-VH37JMQ6XB7JGBJ2
