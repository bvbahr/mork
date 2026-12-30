# Plan

**Only step 1 is approved to be built now:** the ground, the exact sweep, and what a sweep costs. The rules for standing, steep ground and the counted step (DESIGN.md, sections 2 to 5) are what we expect to hold. Each is proven or changed in the step that builds it, its open cases are that step's tests, and it is reviewed there as code. **Nothing of the rules is written before step 1's figure from the reference machine is in.**

Each step is one brief and one review. Everything stays on `task/facet-body`, in `core/src/movement/facets` and its tests; `core/src/movement.rs` gets the module's declaration and nothing else. The benches alone go into `server/tests/world.rs`.

A stop means: write down what was found and take it to the parent before going on. A rule that a step changes is changed in DESIGN.md in the same commit.

Every test is first run with the fault DESIGN.md's section 12 names for it, that fault alone, and the step's report lists each fault with the test that failed. A test that stays green with its fault in is not done. What would disprove a check is written down before it runs, and one added later says so.

## 1. The ground, the exact sweep and what a sweep costs

Cells, marks, overlap and sweep in whole numbers; the convention for zero, rounding and a box's size; what face a sweep met. The cells gathered once for a body within a provisional box, their flags, and the contact found by tangents. The two patches, the strewn marks and the foam as test data.

- *Proves:* the box never overlaps the ground after a sweep, at any speed, for every habitus, and never ends on the far side of a thing. And whether a sweep can be cheap enough.
- *Tests:* section 12's for step 1, all of them across a chunk's border as well, which the prototype did not have. For the voxel that hangs alone, a sweep of 3 m down by a box 1.8 m tall that starts 0.1 m over it ends wholly under it.
- *Stops the task:* one overlap that no plain mistake explains. The proof is then wrong, and the design falls with it.

**The bench** is `facet_sweep::bench` in `server/tests/world.rs`, ignored as the benches beside it are, so no new run is needed:

`mise run deploy <unit> world --ignored --exact facet_sweep::bench`

- *What it times:* passes of 256 turns, on both patches, untouched and with the strewn marks, over a chunk store shaped like the server's. A turn gathers its cells and makes 26 sweeps with the box of zombie_1. Each body has 60 places, 0.1 m apart along a heading of its own, let down onto the ground by a sweep before the clock starts, and pass *n* uses place *n* mod 60.
- *The 26 sweeps:* 10 along a level axis by 0.1 m, 2 the same from 1/16 m higher, 2 up by 1/16 m, 10 down by 1/16 m and 2 down by one unit. This is the order of the prototype's walk, once for the jump and once for the step. It is read from the code, not counted.
- *What it says:* the p99 of at least 10,000 passes on each of the four grounds, divided by 256 · 26. The worst of the four is held to the bound. It also says how many sweeps met something, and the time of the gathering alone. Then, for the same bodies, the p99 of a pass in which each turn gathers once and walks once, 13 sweeps.
- *Before the run:* the parent says when the reference machine is free. The run has to be on the performance governor, which it checks itself.

| The worst p99 of a sweep | What is done |
|---|---|
| at most 0.19 µs | step 2 |
| over 0.19, under 0.38 | ask the whole marked cell before its voxels, and what else a profile there shows, one at a time, each measured. If it is still over when they are used up, the parent decides, with the figures |
| 0.38 or more | the same choices are tried. If it is still there, the task stops |

The bound's arithmetic is in DESIGN.md, "What a sweep may cost". It is not touched after the run.

**What came of it: over, at 0.279 µs, with the choices used up. The parent's decision is to go on to step 2.** No limit moves. What the figures say of the limits, with the prototype's counts of sweeps:

| a cost by count | as counted today | with the jump answered out of the step's own walk | measured: a pass of one walk a turn, p99 | limit / stop |
|---|---|---|---|---|
| 256 hunters' turns, untouched ground, rough / calm | 1.37 / 1.26 ms | 0.71 / 0.73 ms | 0.82 / 0.84 ms | 1.3 / 2.6 ms |
| the same, edited | 1.65 / 1.49 ms | 0.92 / 0.95 ms | 1.07 / 1.11 ms | 1.3 / 2.6 ms |
| one step of 71 sweeps untouched, 77 edited (a player's p99 count, rough) | 14 / 21 µs | the same | not timed | 15 / 30 µs |
| 12 steps of that count | 170 / 248 µs | the same | not timed | 167 / 334 µs |

- *The measured passes,* at `826799f5` on the reference machine, are under 1.3 ms. Their walk has 13 sweeps where the second column has 12. By the column's arithmetic 13 would come to 0.76 / 0.78 ms untouched and 0.98 / 1.02 ms edited, so the passes are 8 to 10 % over the count.

- *The second column:* one gathering and 12 sweeps a turn, a hunter's counted step, on the figures of `0210a6a3`: 256 × (g + 12 × (s − g / 26)), with s the p99 a sweep with the gathering in it and g the gathering alone a turn, in µs rough 0.200 and 0.729, rough edited 0.268 and 0.672, calm 0.206 and 0.702, calm edited 0.279 and 0.692. It is the most the choice can save by count, not a time that was measured: the jump still has to feel its way up to its apex.
- *What would disprove it,* written before any run of the bench's second timing, one gathering and one walk of the same bodies: a worst p99 for a pass of 256 such turns over 1.3 ms, the limit in DESIGN.md. The bench's walk has 13 sweeps, one more than the column counts.
- *The last two rows* set a player's p99 count of sweeps against what a sweep costs at p99 in a hunters' pass. Neither is a percentile of a player's step or of a replay.
- *Why go on:* a hunter asks for its jump by walking the step a first time, and the bound counts that walk. By count it is nearly half of what a horde pays, and it goes with step 3's first choice, which cannot be tried before there is a step.
- *What it does not mend:* by these counts a player's step and a replay on rough, edited ground are past their limits, 21 against 15 µs and 248 against 167. How often a real step is over, the counts cannot say; step 3's gates on single steps and replays do. What would lower it is fewer sweeps in the tail: step 3's second choice, not feeling again what stopped the last tick.
- *What would show the decision wrong:* step 3, with both choices in, still over 1.3 ms for the hunters or 15 µs for a player's step. It then ends as written there.

## 2. Walking, standing and steep ground

What bears a body, legs in their parts, following the ground, the slide down and along, jumps and falls. No step up yet. DESIGN.md's sections 2 and 4.

- *Proves or changes:* the one rule for bearing; the limit along a walk and its 1/8 m of play; criterion 3, and criterion 1 on natural ground.
- *First:* the slide along the line that two planes share. Without it the trial cannot part 49 from 51 degrees where the sides are very steep. If it still cannot, the report says what it can part.
- *Tests:* section 12's for step 2. Asserted for a walk are both bounds of DESIGN.md's section 4, over the whole of it and over its worst stretch.
- *Records:* contacts from the sweep itself, every lift, and for a walk that stops, all the facets the body touches.
- *Stops the task:* a body that sticks on untouched ground of either patch where a jump cannot free it; or one that makes no way *without a jump* where every facet within its reach is within the limit.
- *Watch:* content's new check may refuse a kind that loads today. None of the base game's comes near it.

**What came of it: the rules hold on ground that is open above, and step 2 ends there.** Its review and the check of the fixes left one fault open: a body is raised to get over what it runs along, and what it meets only while raised is taken for a wall. That is not mended by one more fix to a turn or to a climb. The step up raises a body by half a metre, where these raise it by centimetres, so one rule for every raised move is made and proven first thing in step 4. Two pieces of 60 degrees with 2 mm between them stay untried, as no depths for them were found.

## 3. The first look at the cost of a step

First the reach (DESIGN.md, section 7): worked out from content over every mode, the speed a body brings along, the jump's apex and the ladder's ray. Then the cells are gathered within it instead of the provisional box, and the ground counts what is read outside.

A tick that reaches further than cells may be gathered leaves the body where it is, and for good if its next tick reaches as far. So the reach refuses such content at load, and its test is a long fall at full speed, not one refused tick.

Content also has to be held, for a kind that walks on facets, to what the step can move: walk, climb and flight at `least_speed` or more, and a first fall (gravity or the terminal speed, whichever is less, over one tick) of one whole unit of the grid. Today's check lets a first fall of a quarter of a unit through, and such a body never comes down.

The bench gets two cases beside the free walks: the narrow gully under a roof (`h = x + |z − 2|` m, a roof at `y = x + 4`, a box 0.25 m in radius and 1,573 units lower than 3.25 m, walked up and down along `z = 2`), which costs hundreds of sweeps every tick, and hunters pressed against a wall. Each case's sweeps are counted by what they were for: walking, following down, climbing, asking whether the body is borne, falling. The 369 counted so far is no ceiling. The time comes first, then any bound that would change how a body moves.

The bench is `facet_step::bench` in `server/tests/world.rs`, on the reference machine

`mise run deploy <unit> world --ignored --exact facet_step::bench`

and by hand in a short form with `MORK_FACET_PASSES`. Today's step and the new one take turns over the same bodies from the same starts: passes of 256 hunters with the jump each asks for, whole replays of 12, and single steps. The jump is the step's own answer. The step up is not built and is stood in for where a grounded walk was stopped, its feeling and both its levels, the answers thrown away. The sweeps of a turn are counted in a run of their own.

- *The gully's bodies start on the floor and hold their heading.* Let fall, they came to rest against the roof, where a climb has no room to begin and a tick costs some twenty sweeps.
- *The gully's bodies have a terminal speed of 30 m/s:* at their height a faster fall would take more cells than may be gathered, and a kind that did could not walk on facets.

- *What the limits are held on:* the four patches and the pressed hunters. The gully decides none of the three: they are p99s of a population, and none stands in a crack with a millimetre and a half to spare. By its count it is far past them (759 sweeps a player's step, some 150 µs at 0.2 µs each, where the task stops at 30), so this is no verdict that the run could give.
- *What the gully decides:* a ceiling on the work of one tick.
  - *Trigger:* the p99 of a player's step in the gully. Over 30 µs, a tick gets a cap on its sweeps, past which it ends where it last stood borne.
  - *The cap proposed:* 30 µs over the p99 of what a sweep costs, over the single steps of 100 sweeps or more, on the patches and in the gully apart; the dearer of the two holds. A sweep of a short step looks dearer, as fewer share the gathering, and that is the side to be wrong on.
  - *The proof:* that figure only proposes. The cap is proven by the bench's next run with it in: no place's p99 of a player's step over 30 µs. The costliest step of each place is reported beside it and decides nothing, as one interruption of the machine can make it.
  - *Ordinary ground:* if it reaches that cap in the long random runs, the cap is the smallest that ordinary ground does not reach, and the parent is told what a step then costs at the worst.
- *Goes on:* within all three limits: 1.3 ms, 167 µs and 15 µs, each at p99.
- *Over a limit, under twice:* the next choices from DESIGN.md's table one at a time, each measured. If they are used up and it is still over, step 3 ends as step 7 does: the parent gets the figure, what each choice gave, and what it takes from the horde's headroom, and decides.
- *Stops the task:* at twice a limit or more (2.6 ms, 334 µs, 30 µs) once those choices are in.
- *Before the run:* the parent says when the reference machine is free. The limits are not touched after it.

### What would disprove a cheaper step

Written before any of the choices was tried or counted. The samples are the bench's own, and a trial that does not first give the reference run's counts again on them is no evidence.

- *How many sweeps a step may have:* the limit less what a step costs before its first sweep, over what a sweep costs after it, for each ground. 15 µs for a step's p99 and 167 µs for a replay's. A set of choices that is over on any of the four grounds has failed, however much it saves.
- *Any choice:* a box in the ground after a tick, a rise without footing, a climb past either bound of DESIGN.md's section 4, a read past the reach, a body stuck on untouched ground, or promotion that says otherwise than the step. One case is enough.
- *Whether a body is borne, in one look:* a slope of 49 degrees that does not bear or one of 51 that does, plain or as a gully's line, at any rate; a body that neither bears nor gets down, tick after tick; a body called borne that touches nothing.
- *A cheaper climb:* a walk on calm ground that stands with no facet past the limit to explain it; a place the walk of today gets to and the new one does not, unless a rule that is named says why.
- *One rule for raised moves:* either of the two cases of DESIGN.md's section 5 that still hangs or stops early, turned or mirrored.
- *The tick before over again:* one answer that differs from a fresh step's by a bit.
- *What is not worth its code:* a choice that takes nothing off the p99 on any ground once the others are in.

The first set of choices was reviewed as not sound, and seven of the eight tests made of the review's cases show faults that today's step does not have. The eighth, a peak with more faces than are held, came out right all the same. Written before that set was mended, and held against the mended one beside all of the above:

- *Each constructed case* that today's step passes: the mended step passes it too, turned to all four sides. A case that only fails to show its fault is made sharper and not left out.
- *Bearing:* a body called borne by a face it would not run into if it slid. The rule for what bears does not change, so on the patches' own places the new question and today's differ only where both are within the rounding of the limit; every other place where they differ is looked at and explained.
- *A stop for good:* any walk that stands where today's step, from that very place and with the same input, gets on within both bounds of section 4. This is asked of every place where a walk of the trial comes to stand, and none may be left. (Missed, and changed knowing it: step 3b.)
- *A box that does not fit:* a place on the way between where two parts end at which no box of the body's full height is clear, going up or down.
- *Shorter walks,* compared in pairs by the way made good along the heading up to one tick: each that is half a metre or more behind and each that only the new step holds up is followed from the first tick in which the two part, with the choices switched on one at a time, and the choice that does it is named. One place lost for good with no rule of the design that says so, or one on calm ground with no steep piece at it, and the set is not recommended.
- *A short body:* any height content allows whose feet get less high in one move than main's step lifts them.
- *What rounding adds up to:* more rising parts in a tick than section 4's bound counts.
- *The counts,* taken with the bench's own percentile: today's step has to give the reference run's figures exactly, or nothing counted beside it stands. Over 15 or 167 µs by the count with no step up in it, on any of the four grounds, and the set has failed.

## 3b. A cheaper step, and what a raised body meets

**What step 3 came to: over, at twice the step's limit** (STATE.md's evidence). Two things make the tail: asking whether a body is borne, and climbs that try part after part in vain. A trial of what DESIGN.md's table marks "step 3b" brings the count of a step to under a third.

**The rule for raised moves comes with it and not in step 4.** Only the feet are raised (DESIGN.md, section 5). That mends the two open cases and is what makes the climb cheap, so a cheaper climb built without it would be thrown away.

The trial is `U-DTHOFXEEUHXOL5IO-cost-trial-2.diff` in `/scratch/agent1/mork/facet-body/`: the mended step is `facets/mend.rs`, the review's cases are `facets/review_tests.rs`. The tests are taken over. The step is there to compare counts and moves with, as it carries its rules behind switches.

**One of the marks above was missed, and it is changed knowing the result** (the parent, 2026-12-24). A walk that stands for good where today's step gets on: on the six seeds the rules were made on none is left, on six fresh ones ten of 19,200 are, where today's step has 25 such places of its own. "None may be left" asked for more than today's step keeps to, and only a memory of earlier ticks in the state, the wire and the save would reach it. That costs more than a body that stands before ground it may not climb. As the new mark was written after those seeds were seen, they prove nothing for it. The built step is held to it on six more, 37, 41, 43, 53, 59 and 61, which nobody runs before both commits are in:

- *No more such places than today's step has,* for the player and for zombie_1 each, on the six together. The eight rows of ground and kind are all reported, and each row that got worse is followed before anything is accepted. One sum for both kinds would let one pay for the other.
- *The same question of both steps:* both walk to one tick, every stop on the way is counted and not only the first, and a pair is followed from the last tick in which the whole state was the same, not the place alone.
- *Each beside a facet past the limit.* One on ground without such a facet stops step 3b.
- *None holds a body fast:* from each, a walk straight back and one to at least one side get half a metre away within a second. A body that stands and cannot be turned away is stuck, which criterion 1 forbids. One such place stops step 3b, whoever's step has it.

No rule is tuned on what these seeds show. If they miss, the set goes back to the parent.

**The mended design was checked and is not closed, so step 3b is cut down and not mended again** (`/opt/coding/share/mork/facet-body/step3b-mends-check.md`, 2026-12-24). Both faults in how a body moves come from rules made to save the last few sweeps. The part aimed before a steep piece throws away the one landing that crosses a strip of 44 mm. The laid-out slide forgets how far it has already sunk when it meets a second face, and calls a body borne that slides. What is built instead gives up those sweeps:

- *A climb tries what it tries today:* a whole part and three halvings, in today's order. No quartered lengths and no aimed part. By the trial's counts and times this is a little dearer and lies at the replay's limit on strewn rough ground.
- *The laid-out slide only answers where it cannot differ from the turned fall.* Wherever a second face is met after some of the fall is spent, or what decides is close, the turned fall is asked. So its test is not a tolerance: over the random runs and the bench's samples the two never differ.
- *No way down in parts.* It served the gully alone, and the gully gets its cap anyway.
- *What a turn along a wall may take back* is built only if zombie_1's place on the calm patch stands without it.

Built in this order, each a commit of its own with the bench's counts beside it, so that a wrong one can be told from the other:

1. *The feet alone are raised,* in the turn of a fall and in a climb. First, because it mends faults. A part that lacks room is tried again at a length its own way has room for, and not by the least room of the longer one. Tests: section 5's two cases in eight forms, red before it, and the reviews' for the lintel, the strips of 40 and 44 mm, the gully, short bodies and a roof that comes down as the floor rises. `a_leg_that_ran_out_of_parts_is_nothing_to_jump_over` gets its longer leg here, as its own no longer runs out, and counts the parts that rise.
2. *Borne, by laying out the slide.* Tests: all of step 2's for bearing, unchanged, the ridge, borders, a body just off its ground, and a whole block 4 and 6 mm beside a body on a slope of 2. That too many faces are told is shown by a look that may hold one, in a gully that has two.

- *How many sweeps there is room for:* on gpc21 beside the old step in one run, a step costs 1 to 1.8 µs before its first sweep and 0.2 to 0.3 for each after it. Set on the reference run, 15 µs are some 57 of the old step's sweeps on rough ground and 40 on strewn, and 167 µs for a replay some 750 and 530. On strewn ground nothing is left over.
- *Expected on the reference machine,* from old and new timed by turns on gpc21, and so no evidence. The table is of the set that was not built; with today's halvings a step came to 11, 15 to 16, 11 and 13 with no stand-in, and a replay to 123, 170, 115 and 157:

| p99, µs | rough | rough strewn | calm | calm strewn | limit |
|---|---|---|---|---|---|
| a step, with today's stand-in | **15 to 16** | **20 to 21** | **15 to 16** | **18 to 20** | 15 |
| with the leaner one | 11 | 15 | 11 | 13 to 14 | 15 |
| with none | 10 | 13 to 14 | 9 to 10 | 12 | 15 |
| a replay, with today's stand-in | 141 to 150 | **209 to 216** | 142 to 150 | **183 to 190** | 167 |
| with the leaner one | 114 to 120 | **176 to 180** | 112 to 116 | 151 to 155 | 167 |
| with none | 106 to 110 | 163 to 168 | 100 to 104 | 140 to 145 | 167 |

- *What that leaves for the step up:* 1 to 5 µs of a step, and of a replay **nothing on strewn rough ground,** where it is at its limit with none. The leaner stand-in takes it over by a tenth. So I expect step 4's first timing to be over there unless the sweep or the walk gets cheaper first, and that the parent has to weigh parts of 1/8 m then.

**The reference run is repeated once both are in and reviewed,** by the parent, with the same command. The bench then runs and keeps three stand-ins for the step up, on all four grounds, for the step and the replay: today's, the leaner one of section 3, and none. The limits are held on today's, as a stand-in changed to pass would prove nothing.

- *Goes on to step 4:* within all three limits.
- *Over a limit only with the stand-in, and within with none:* step 4 goes ahead on the condition that stands there. Expect this on all four grounds.
- *Over with none, by however little:* step 4 is not begun. The limits are not touched after a run, so the parent takes the three runs to the owner with what is left to choose: parts of 1/8 m, smoother ground, or a step that may cost more.
- *Stops the task:* at twice a limit, or anything under "What would disprove a cheaper step".

**The gully's cap comes after that run.** Its trigger stays: over 30 µs at p99 in the gully. By count a step there goes from 1,024 sweeps to 197, at 0.2 µs each some 40 µs, so I expect that it is needed. It is proposed and proven as step 3 says. The most sweeps seen of a step on the patches is 148, on strewn rough ground, so a cap near that would reach ordinary ground.

### What step 3b came to, and what the parent decides (2026-12-24)

It is built and right, and over by count: less the stand-in some 75 sweeps for a step where there is room for 57 on rough and 40 on strewn ground, and some 880 for a replay where there is room for 750 and 530. The player also stands for good where today's step gets on more often than the other way round, 49 walks against 17 of 19,200. **No more is built to save sweeps, but for one thing tried once.**

**Lengths each a quarter of the last,** three of them, in place of the whole part and three halvings: a sixteenth of a metre, a 64th and a 256th. The trial had almost no walk that stood for good with them, and fewer sweeps. They were cut together with the part aimed before a steep piece, and it was that part, not they, that failed on the strip of 44 mm. Written before they are tried on the step as built; kept only if all of these hold:

- every constructed case passes, the strip of 44 mm among them, turned to all four sides;
- on the twelve seeds already used, the player and zombie_1 each stand for good no more often than today's step, none held fast;
- no more than the 122 walks behind that the halvings have;
- no p99 of a step or a replay goes up on any of the four patches.

One missed and they come out again, with a row in DESIGN.md's table. Nothing is tuned to make them pass.

**What "beside a facet past the limit" means** is mended, as today's step failed it 28 times of 33. The tool asked at the mark, which is up to a quarter of a metre before the place where the body comes to stand, and within a unit, where a climb stops as far off as the shortest length it tried. So it is asked where the body stands at the end, within that shortest length.

*Asked that way, the new step has none of its 58 places without such a facet, and today's has 15 of 33.* Each of the 15 was looked at. Eleven are corners of cubes and cuts on strewn ground, which are walls to both steps until step 4. Four are one place whose steep facet is 6.8 to 8.3 mm off, where the distance is 6.6: today's climb halves the way it got and not the length it asked for, so it has no fixed shortest length. All 15 stand before something no body may climb, so the measure asks the right thing. **The new step is held to it as it stands,** and a cube or a cut face met there counts as well as a facet past the limit, until step 4 gives the way up. The tool tells the two apart. The distance stays.

**The six fresh seeds** are run once, last, and only if the twelve meet the marks above. If the twelve do not, the six stay unrun, and how often a player stands goes to the owner beside the cost.

**The mark "none holds a body fast" is missed as it was written, and is changed knowing the result** (the parent, 2026-12-24). Asked from where a body ends, the pairs find two that no heading leads away from, one of each step's. Drawn from the patches' files, both stand in pits two voxels by two that the strewn acts dug, a body 0.7 m wide in a hole of 1 m. The mark was meant for a body that the step wedges where a way out is open, and its words do not say so. The drawing is of the voxels' middles, which shows a ring and does not prove the body shut in (`/opt/coding/share/mork/facet-body/step3b-fixes-check.md`). So neither the drawing nor my word decides it, but this, written before it is built:

- *The tool leads a box out.* It starts at the body's end, a little smaller than the body on every side by the grid's step, and goes over a grid of 1/64 m. At every point it drops to the floor, and to the next one it may rise by what the limit's slope allows in that way and no more. Every place it reaches is asked with the ground's own overlap test and not with the step.
- *Shut in* is a body whose box gets nowhere half a metre away. That is the ground's doing and is counted by itself. The box can miss a way all the same: it may drop into a slot that the body spans, and a body crosses a narrow lip within one part that the box may not rise over. So the other step is asked from each such end too, and an end that it gets away from is told as in doubt and looked at.
- *Held fast* is a body whose box gets out where the body does not. One of the new step's stops step 3b, these two included.
- *The tool is shown to tell them apart* on a body in a pit, on one beside an open way that only a box a little smaller finds, and on one on open ground.

That the new step comes to a pit which today's passes by is no fault. The two part by millimetres before a steep piece and by metres after a fall, both ways round.

**The gap that a fall passes though it is too low goes to step 4** (the parent, 2026-12-24). It is the review's first finding: a fall's turn goes with the feet drawn up, and between its start and its end nothing asks whether the whole body fits. The mending is not closed. It forgives a second face that only leans like the one slid along, refuses a gap that fits, and gives up half a fall. It had its one round, so it comes out and the other five stay.

- *Why it waits:* it takes a fall down a crease between cubes and under a roof, and the body still ends where it has room. What a step costs does not hang on it, and that is what the owner is asked next. Step 4 raises a body half a metre beside blocks and needs the same question answered.
- *What answers it:* the whole body goes down the line in short pieces (DESIGN.md, section 2), built in 4a. The body of 1.5 m that was to fit in the review's gully does not: the cubes leave 0.5 m and it is 0.625 m wide. A hung ledge takes that gully's place in the tests.
- *Until 4a is built* criterion 1 is open for falls, and STATE.md says so.

**Two faults that only the long run meets come before the reference run** (the parent, 2026-12-24). On seeds 71 and 73 a body left alone under a low roof never comes to stand, and one on calm ground stands with no facet past the limit told. Both are there before the review's mending too. The seeds of the earlier long runs had met neither. Each is traced first: to the commit it came in with, and to whether the step or the test's question is wrong. One that an existing rule should have covered is mended with a test of its own. One that asks for a new rule comes back to the parent, as a rule added late is what step 3b was cut down for.

*Traced (STATE.md), and decided before the reference run:*

- *The body that never comes to stand* is the step's fault and older than step 3b. Its fall is turned along two steep faces whose line is all but level, while what it lies on falls away at the limit. So each tick begins again from rest, without footing, for up to 5.6 s in the longer of the two. **It goes to step 4** with the low gap. Both are the one question of how a fall is turned, step 4 has to answer it, and two rules made apart for it would be tried against each other. Until then criterion 1 is open for this too, and seeds 71 and 73 stay its test. What the rule costs is not in the reference run, and the owner is told so.
- *The stop on calm ground* is the test's question. The body stands under 1 mm before a facet of 53 degrees, and the test looks 2 units round it. A climb that tries nothing shorter than an eighth of its first length may stop that far before what refuses it, as the pairs already ask. The test gets the pairs' distance, 6.6 mm, knowing the result. It has to stay red on each of the climb's named faults that it was red on before.

**The cost goes to the owner,** with the reference run of the reviewed step and its three stand-ins, as written above. What will be offered, written before that run:

- *A step that may cost more:* 30 µs, and 333 µs for a replay. The 167 µs are 2 % of a frame at 120 Hz, while the game's budgets are written for 60 Hz (D-CBCY4M2MH23FPM7A), where 2 % are 333 µs. Eight players' steps at 30 µs each are 0.24 ms of the tick's 8. Step 4's step up has to fit in as well.
- *Parts of 1/8 m:* by the prototype about a fifth fewer sweeps, and a coarser grain of the slope rule. Not tried on the step.
- *Smoother ground:* fewer steep pieces to stop at, against the ground the owner chose.

The hunters' limit is met and stays as it is. If the run shows a step over 30 µs or a replay over 334 with nothing standing in, the task stops, as step 3 says.

### What the run came to, and the owner's new limits (2026-12-24)

rob1, 14349a2a, unshared (`/opt/coding/share/mork/facet-body/step3b-rob1.txt`), p99:

| | rough | rough strewn | calm | calm strewn | limit | stops at |
|---|---|---|---|---|---|---|
| a player's step, µs, with today's stand-in / with none | 25.9 / 22.5 | 36.4 / 32.5 | 25.7 / 22.4 | 30.8 / 27.8 | 15 | 30 |
| a replay of 12, µs, the same | 243 / 216 | 366 / 335 | 234 / 205 | 324 / 296 | 167 | 334 |
| 256 hunters over today's, µs | 643 | 876 | 611 | 751 | 1,300 | 2,600 |

On strewn rough ground both are past the stop with nothing standing in. The 30 and 333 that were to be offered are missed as well, so they were no way out.

**The owner took the two limits recommended below** (sheet facet-body/ground-cost, 2026-12-24), and judges how often a player stands still once one can walk there. Step 4 goes on under them.

*What cannot be offered as cheaper:*
- *Parts of 1/8 m* save nothing on the step as built. With the climb's shortest length kept a step's p99 goes from 81, 81, 81 and 77 sweeps to 96, 99, 100 and 95. With that length doubled it is 83, 81, 80 and 74, and the player stands for good 72 times and not 50. So they were not timed.
- *Smoother ground* saves at most a sixth, by the calm patches beside the rough ones.

*What holds instead,* **chosen knowing the result:** 50 µs for a player's step and 500 for a replay of 12, at p99, with step 4's work in it and nothing standing in. They are shares of what the game has to give, and no budget asks for these and no others:
- *The client:* its main thread has 8 ms a frame at p99, and no system may take more than 3 in any frame (D-CBCY4M2MH23FPM7A). It uses at most 1.84 at p99 (run 20261223T191428Z-scenarios). 500 µs are a sixteenth of the 8. A pump replays once, however many words it merged.
- *The server:* eight players at 50 µs are 0.4 ms of the tick's 8.
- *What is left for step 4* is 17.5 µs of a step and 165 of a replay over the run with nothing standing in, and 13.6 and 134 beyond today's stand-in. Whether the real step up and a fall's turn that asks for the whole body fit in there is not known.
- *There is no second margin.* Over either, the task stops and the owner is asked again.

*What has to be shown beside these two, and stops as they do:*
- *A long replay under 3 ms.* Twelve is a sample. The base content lets an input lead by 15 ticks, silence of the server adds to that, and the ring takes 512. At a step's p99 on strewn rough ground, 3 ms are some 83 steps, not three seconds. By the count a replay of the most that content allows is several times over, so a replay has 5,200 sweeps and not one more, and one that asks for more is thrown away as a whole and the client shows the server's word (DESIGN.md, section 8). Step 4's runs time replays that use them all.
- *The gully's cap.* It was to keep a step under 50 µs there and not 30. At 0.575 µs a sweep, the dearest of this run's by the rule of step 3, that is some 87 sweeps, and ordinary ground goes to 361. By that rule the cap is then the smallest that ordinary ground does not reach, 384 (DESIGN.md, section 8), so a step in the gully stays dearer than 50. In the run as it is, 256 hunters in the gully take 80 ms, and with the cap some 44 by the count: five of the tick's budgets still. That stays open for slice/faceted-ground's measuring.
- *The whole on one machine,* before any of this comes to main (slice/faceted-ground): the siege (5.06 ms today, some 6.2 with the hunters' 0.88 and eight players' 0.27 added), the pursuit beside edits (5.57, some 6.7), and a client that plays on the machine that hosts eight. The sums foretell no p99.

*A replay only where the server disagrees* would take most replays away and leave the dearest as it is. It belongs to the callers and not to this task (slice/faceted-ground).

**The review of the sheet and of the last code** (`/opt/coding/share/mork/facet-body/ground-cost-review.md`) leaves two faults in the tools, both taken:
- *Shut in* can hide a body held fast where both steps share a fault: a body a little wider than a pit stands on its rim, and the smaller box falls in. So the box is led out in the body's own size too, and either that gets out makes it held fast.
- *The calm test* takes a steep facet 6.6 mm off on any side as a reason to stand. Only one in the way asked for is a reason. On the other sides it stays at 2 units.

## 4. The step that counts

DESIGN.md's section 2 for a fall's way, section 3 for the step up, section 8 for the cap and the long replay. A throwaway trial has run all of it (`/opt/coding/share/mork/facet-body/step4-trial-3.diff`, the tables' tool in `step4-trial-tables.rs` beside it). The code is written anew from the design, with its tests. The trial is for the grounds and places its checks were run on, not for its code. The small steps come in this order, each one or two commits, and each test is seen red on its fault.

**4a. A fall in pieces.** It comes first, as it stands alone and closes criterion 1 for falls.
- *Builds:* section 2's "The fall and its question", in the order it is written in. The counter comes with it, and the cap where it ends a fall.
- *Tests:* section 12's marked 4a, and seeds 71 and 73 at 300 times.
  - *The falls in parts are asserted,* to the bounds of section 12. In the trial `a_fall_in_parts` and `made_falls_in_parts` only print, as do its slots, so a copy of them proves nothing.
  - *Two tests that are there ask for what no longer happens.* `a_turn_given_up_costs_no_way_sideways`: its body now stands after a centimetre, so it gets a new case or goes. `a_fall_slides_a_low_body_as_it_slides_a_tall_one`: 0.4 m stays held to the same place. 0.11 m is held to 64 units on the four grounds without a corner. On the two creases, `x + z + 1.5|x − z| − 2` and `3|x| + 2z`, its shorter pieces pass a corner elsewhere, by up to 11 cm, so there it is held to the same footing in every tick.
- *Stops it:* a constructed case not met; a tick that falls 1/64 m or more and ends neither borne nor lower; a p99 on a patch over 80 sweeps for a step or 880 for a replay, with nothing standing in. The trial had 76 and 861.

**4b. The step up — Built.** First what a cell says of its marks and its field, with the levels (`cells.rs`); then the step itself (`step.rs`), and last the replay's 5,200-sweep bound (`facets::replay`) and the bench without its stand-ins (`server/tests/world.rs`).
- *Builds:* section 3's rule in the walk (feet raised alone, no preliminary whole-body lift; unknown unheld chunks kept apart from solid in level checks; count-rule eligibility decided from content's `step_height`), and the bench without its stand-ins. Their runs give way to long replays (64 bodies × 5 runs on each of the four patches and the gully): unbounded 5,200-sweep replays told with whole steps and a linear time-vs-steps fit across the replays (held to no limit), and `REPLAY_RING`-bounded replays (`<= 512` steps or 5,200 sweeps, whichever comes first, held to 3 ms).
- *Tests:* section 12's 13 rows marked 4b (`step_tests.rs`, `cells.rs`), each first seen red on every named fault alone, with the tightened patch table test (counting every landing unconditionally and forbidding unexplained single-block misses), validated 1 m body R6, literal 5,200 exact-boundary R7, and full tables run by hand. Two of `reach_tests` that jumped at a cube now stepped onto were raised to two voxels: `a_jump_is_asked_from_each_layer_up_to_its_apex` and `a_state_on_the_ground_brings_no_rise_to_read_past_its_room_with`.
- *Proves:* criterion 2 for the player and all three mobs (`bogling`, `gorehorn`, `zombie_1`): under 28° on calm ground 100 % of single blocks are stood on, on rough ground 100 % under 12° and 99.93–99.94 % at 12–28° (missing only hanging blocks A and B, criterion 2's accepted exception per owner sheet `hanging-blocks`, 2026-12-25, 0 others), and 0 steps from level 0 or below onto level 2 across every table run. Also closes criterion 1 for edited-ground seams, stepped 2 m tunnels, low roofs over rims, and the calm overhang.
- *Changed from the trial:* passing `climbed.stop.or(found.met)` as the blocking face to `step_up` (instead of the initial slope facet) slightly improved 1-deep hole exits (up to 99.19 % rough 12–28° and 90.98 % calm >28°); `Reach::room` guarantees headroom to `y + 2` for bodies under 0.25 m; `Cells::natural` and `Cells::marked` obey the reach bound and keep unheld chunks distinct from solid in level checks; no preliminary whole-body lift is needed for validated content; the hanging-block rule is isolated in one function (`cube_level` in `cells.rs`).
- *Records:* every miss, unmade fixture count, slope lift onto level 2 (2 total, 36.41 mm and 43.48 mm), 30 Hz jump results for A, B and 1-deep holes, the `3d154cb6b` rob1 run (hunters 0.837 ms, replay of 12 377.2 µs, step 38.8 µs all within limits; 15 of 128 unbounded strewn long replays > 3 ms at up to 3,862.9 µs / 1,105 steps), bench p99 sweeps beside 4a's, 300× runs (seeds 71 and 73), and 12-seed pairs stand in `STATE.md`.
- *The reference machine, at `9a7b2e7e3`:* within every limit, the long replays' too (STATE.md, Next). Step 4 goes on.
- *The check of the fixes* (`/opt/coding/share/mork/facet-body/step4b-fixes-check.md`) found nothing left to mend in how a body moves. What it left open is in the kept test and in what the documents claim, and is 4c's first part.

**Then the run on the reference machine, before anything further.** This is the first commit with the counted step whole. It is held to 1.3 ms, 500 µs and 50 µs with nothing standing in. Over one of them step 4 stops and the owner is asked again. Foretold are some 37 µs a step, 381 a replay and 0.93 ms for the hunters. A step over 41 µs or a replay over 420 disproves that and is explained before 4c, though it stops nothing by itself. The trial's own forecast is disproved already, by the dearest price of a sweep (DESIGN.md, section 8), so this run is what decides.

*The long replays,* the gully's too, are held to 3 ms each and not at p99, as the budget is for any frame, bounded by `REPLAY_RING` (512 inputs) or 5,200 sweeps, whichever comes first (the longest a client can ask for). Each is timed five times over and its fastest time counts, which leaves out what the machine did meanwhile and nothing of the work. The greatest of these is held to 3 ms. Over it, a step itself has to count in the bound: step 4 stops and the owner is asked. Unbounded 5,200-sweep replays stay reported alongside with their whole steps and a linear time-vs-steps fit, held to no limit.

**4c. The cap on a tick's walk — Built (with review fixes and owner probe).** Plain 384-sweep cap (`cells::CAP`, `Walker::over` in `step.rs`), with the check of 4b closed first (`25e07ceb9`, `e57c38b3a`, `4f1f61188`) and all five review findings plus the owner probe closed in `3fb4b517e`, `1aae32b19`, `0b8bb42d6`.
- *Part 1 (closed before the cap, tightened in fix 3):* `check_patch_column_blocks` walks high starts above block top too, separates `stayed_above` from starts descending below the top (classified as approaches), accounts for every dropped start by named kind (`stayed_above`, `stood_on`, `held_known`/`held_wall`, `held_steep` from the field itself), pins exact counts kind by kind, and was verified red on stopping 0.3 m short, on a broken `bears` check, and on stopping below the top after a high start; a player's aimed-release landing on hanging block A from its high side is proven on the rough field itself (`aimed_on=true`); DESIGN.md and STATE.md wording tightened.
- *Builds:* one shared sweep counter across step, bench and replay (looks counted as 1, reset each tick); past 384 sweeps a walking tick starts no new leg (the loose straight leg included; rising jumps stay untouched), climb part or step up, makes at most one more piece of a fall, keeps parts and speed, drops remaining way without treating it as stopped, and settles clear (jump question ungated). Overshoot ceilings asserted at `458` sweeps falling (`+74`), `730` at 30 Hz on unedited ground (`+346`, with the grounded-to-loose fallback tested), and `799` universal (`+415`, shrunk by Fix 1 and `step_up`'s `self.on`), with jump allowances apart; observed max `469`. `a_leg_that_ran_out_of_parts_is_nothing_to_jump_over` lifts the cap so it reaches its 64 parts.
- *Tests:* section 12's 5 rows for 4c (`cap_tests.rs`, literal `CAP = 384`), each first seen red on every named fault alone; capped-vs-uncapped comparison across 6 seeds with independent `jump_clears` for both kinds (`0/19,200` patch walks parted, `3/9,600` dug walks parted with `0` behind, `718/720` gully walks parted with `1` behind); all facet tests at 300× on seeds 71 and 73 (`119 passed; 0 failed; 4 ignored`).
- *Proves / bench:* all four patches and `pressed` match 4b to the last sweep at p99; gully drops from `772 / 5,200 / 772` to `388 / 4,656 / 388` sweeps and `13/13/13` long-replay whole steps (`12–13` in tests). The reference-machine run for 4c is the lead's after review.
- *The walk that the cap holds in the gully* (seed 11, zombie_1, walk 30, yaw 13124, 1.5 mm to spare): **its real start is `[5.1215, 5.62151, 2.0]`** (not `[5.156, 5.657, 1.9985]` m, which was its capped tick-120 end at velocity `[2.855, 0, 0.922]` m/s). Plain 384 moves `0.036 m` in 30 s vs `28.066 m` without the cap.
  - *Idea 1 tried and disproved:* dropping a reversed round-1 axis past `CAP / 2` moved only `0.041 m` in 30 s and tripped the patch-parting stop (`1/19,200` calm-strewn walks parted under the cap).
  - *Narrowed corner rule tried and disproved:* dropping round-1 speed when stopped by a diagonal closing corner (`grows[0]·wall[0] + grows[2]·wall[2] <= 0`) moved `5.127 m` in 30 s (`< 14.033 m` half-bar) and put `3/720` gully walks behind with the cap (`> 1`), while parting `0/19,200` patch walks.
  - *Owner probe (`gully_held_probe`, `/opt/coding/share/mork/facet-body/step4c-held-probe.txt`):* `player` and `zombie_1` at own size across 12 gullies × 7 spares (`1.5–200 mm`) **disproved** recommending that plain 384 stay as-is (`8/14,080` held at `>= 10 mm` on standing grounds, `1` held all 30 s at `200 mm`; `7/5,888` at `< 10 mm`; all 10 checked cases free on a `0.5°–2.5°` turn, `7/10` under `±2° @ 2 Hz` sway).
  - *It does not stay so:* both rules were removed, and the test `held_gully_walk_gets_at_least_half_as_far_with_the_cap` stays `#[ignore]`; what makes a gully's step so long is B-PBPNAPI6NS5TVLIL.

**The order from here (2026-12-25): step 5, then the first version is played, then 4c2, 4d, 6 and 7 before main.** The owner wants something to play before rare cases are settled.

**4c2. The question of bearing between two steep sides: dropped by the owner on 2026-12-28, kept as B-PBPNAPI6NS5TVLIL.** Four variants were tried and none passed all its checks. What it was to do: The probe says that the cap alone won't do, and the check of 4c's fixes (`step4c-fixes-check.md` in the share's `mork/facet-body/`) that the cost has one cause. Between two steep sides whose own line is gentle, the question whether the body is borne should end when it meets the second side. It does not: `fall` rejects the joint way, but where the body has slid more than 16 units since it met the first, it forgets both faces and begins anew, up to eight pieces and 68 sweeps a question, after every part of a walk. So the cap is reached, one leg takes all of it in every tick, and a body stands still. The same makes 256 hunters there cost 44 ms. A cheaper question mends both, and asks for no memory in the state, on the wire or in the save. That is why it comes before the ways that only share out the cap.
- *First a trial by itself:* the held walks traced piece by piece, then the question settled from the two faces that hold the body. It has to answer as the turned fall does wherever that one settles, which every build with assertions already compares.
- *Done when:* none of the probe's walks with 10 mm or more to spare is held, and fewer than 1 in 100 of the others (the bounds of 4c's probe); the bench's held walk gets at least half as far as without the cap; no walk on the patches differs from today's in any tick; and a step in the gully keeps the owner's 50 µs and a replay of 12 its 500, as on any other ground. That last is a wish, not a stop: what it misses is told with its figure.
- *Stops it:* an answer that differs from the turned fall's where that one did not run out of pieces; more sweeps at p99 on any patch.
- *Goes with it, left open by that check:* no assertion holds a step to 799 at every rate, and the counter's test, the comparison's first ticks and the probe's own walks go without the 30 Hz one; a high start that stands still at once keeps its harmless kind; the comparison by hand calls a differing step capped when only its jump's question was. None is a fault of the step.

**4d. The six fresh seeds and the long runs.** The pairs on 37, 41, 43, 53, 59 and 61, once. All facet tests at 300 times. The records in STATE.md, and what the owner is to feel.
- *First:* the pairs ask what stands beside a stop where the body ends, and a zombie that jumps against a bank ends in the air. So they ask it of the last steep facet, cube or cut met on the way as well. One stop of the trial's was told as beside nothing for that: seed 7, before a facet of 60 degrees.
- *Stops it:* a body held fast; a stop for good beside neither a cube, a cut nor a facet past the limit.

**Settled (owner, sheet `hanging-blocks`, 2026-12-25): a block that hangs in the air, with nothing under it, counts as two and is not walked up.** That matches `cube_level` in `cells.rs` as built; hanging blocks A and B are criterion 2's accepted exception and no longer open.

## 5. The questions beside the step, ladders and flight — Built

Built in `core/src/movement/facets/{climb,flight,questions,reach,step,mod}.rs` (`e857a1f1e`, `94aded9d5`, `fad166dc8`, `8f35ecf0d`, and the final docs/table commit): ladders (taking hold along a facet/cube ray via `Reach::ray`, rung bounds in `walks_on_facets`, pulling onto the hold line including gentle walkable facet slopes, climbing up/down, hatch and top step-off, sideways release, jumping off, `RunTops`), flight and noclip (`Fly` over facet sweeps + `RunTops`; `FlyThrough` with zero ground reads and exact `MIN_Y..MAX_Y` clamp), all questions beside the step (`overlaps_solid`, `fits`, `rests`, `bears`, `stepping_mode`, `held_to_speeds`, `tried`, `ladder_seen`, `reach_columns`, `stand`), unified all-mode entries (`step_actor`, `replay_actor`, `step_jumping_actor`), and the DESIGN.md section 10 caller table for `task/playable-ground`.

- *Proves:* the questions and `step_actor` never disagree (random clear-and-borne bodies across patches, gullies, wedges and ladder tops stay put in the next step; `stand` agrees with `step_actor`), and ladders need nothing beyond the sweeps.
- *Tests:* 10 new tests across `climb_tests.rs` (4), `flight_tests.rs` (3) and `questions_tests.rs` (3), `0.02 s` total (`--test-threads=1`, well under the `0.3 s` budget), each verified red on its named fault alone; walking and all 120 pre-existing facet tests untouched; all 130 facet tests run once at 300× on seed 71 (STATE.md).
- *Left for callers / later:* wiring callers in DESIGN.md section 10 (`task/playable-ground` / `slice/faceted-ground`); the gully held-walk rule (B-PBPNAPI6NS5TVLIL), six fresh seeds (4d), edit agreement (step 6), and reference-machine runs (step 7).

## 6. Agreement over edits

The act that marks several voxels at once, the overlay, the replay against the step. Marks and `stands_in` take their numbers from where the step takes them.

- *Proves:* criterion 4, for the shared step. The client's own prediction is slice/faceted-ground's to prove.
- *Tests:* section 11's cases, and section 12's for step 6.
- *Another host:* the walk's hash is pinned in a test whose name goes into both lists of the Windows job in `.github/workflows/ci.yml`, the filter and the check of its log. The step is done when that job's log shows the line `… the_facet_step_is_pinned_across_builds ... ok`; a green job without it proves nothing.
- *Stops the task:* a difference between hosts. Whole numbers leave only the velocity's `f32` to blame, and that would be main's fault too.

## 7. The gate

Never left out, whatever step 3 said: step 3 measured no real step up. The finished step on the reference machine, with blocks, holes and rows strewn on the patches and hunters pressed against walls, which is the tail. Whole hunters' turns with their jump, whole replays, and single steps, compared as DESIGN.md's "Cost limits" says.

- *Proves:* criterion 5, and that the table of choices was weighed with counts.
- *Within all three limits:* the task can close.
- *Over a limit, under twice:* the choices left in the table are taken one at a time and measured, until it is within or they are used up. If it is still over then, the parent decides before slice/faceted-ground builds on the step, with the figure, what each choice gave, and what it takes from the horde's headroom. The limit is not moved to fit.
- *At twice a limit or more:* the task stops.

## After this task

slice/faceted-ground takes over the generator's integer nodes, the store and the wire, prediction's overlay, the reduced tier and the callers in DESIGN.md's section 10. P256 and L512 are measured again there, with the real store, both tiers stepping on facets, against 8 ms and beside the same build without facets. **The horde's lead asks for that before any of it comes to main.** The reduced tier is where it would show first: a far mob's turn sweeps several times, and its allowance is 1 ms, of which L512 takes 334 µs at p99 today.

When it can be played, two things are judged there that no test here can say:

- whether keeping level speed uphill feels right, at up to 1.56 times the speed along the ground;
- whether being held up by steep facets on rough hills is part of the land or a nuisance.
