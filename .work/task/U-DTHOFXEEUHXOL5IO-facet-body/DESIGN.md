# A body's box on facets

How an actor's box walks, lands, stands, jumps and steps up on faceted ground (D-BBQJOQ6UQIO44Q34).

## What is approved

**Only the ground and the exact sweep (sections 1 and 6) are approved to be built now.** Two reviews upheld them, and neither upheld the rules for standing, steep ground and the counted step. Paper will not settle those.

**Sections 2 to 5 are what we expect to hold.** Each rule there is proven or changed in the step of PLAN.md that builds it, with its open cases as that step's tests, and is reviewed there as code. Section 7's reach is settled where it is first used, in step 3.

"Checked" means run in a throwaway prototype on gpc21, on the trial's own field with its nodes rounded to whole numbers and on small grounds made by hand. "Inferred" means nobody has run it. It is all in `/scratch/agent1/mork/facet-body/`, each name starting `U-DTHOFXEEUHXOL5IO-design-`: `proto` (source), `disproofs.md` (what would disprove each check) and the outputs. The prototype has one flat array and no chunks, so nothing is checked across a chunk's border.

Of the disproofs, those for walks held up on calm ground and for bodies that cannot leave were added after a first run. They are no evidence foretold. One that was promised, walking every climb again in 16 parts, was never written.

## Cost limits

They are engineering limits, not records of what players notice. **Each holds at p99 on the reference machine:**

| What | Limit | Stops at |
|---|---|---|
| the turns of 256 hunters, over today's step of the same bodies | 1.3 ms | 2.6 ms |
| a replay of 12 steps | 500 µs | over 500 µs |
| one player's step | 50 µs | over 50 µs |

The hunters' was written and committed (42f7f013) before any of the new step was run. **The other two are the owner's, of 2026-12-24** (sheet facet-body/ground-cost), chosen knowing what step 3's run came to. They count with step 4's work in and nothing standing in for it, and have no second margin: over either, the task stops and the owner is asked again. The first ones, 167 µs and 15 µs, were missed at more than twice (PLAN.md, "What the run came to"); where the text below reckons with them, it tells how the sweep's bound was found.

- *1.3 ms:* the tick's budget is 8 ms p99. The newest recorded P256 with its burst stands at 5.31 ms on the performance governor (run 20261223T195613Z-scenario-world), today's step included. Half of the 2.69 ms left is the most the ground may take: bashing, corpses and the wire of the new ground want the rest. Since then far mobs walk, and P256 stands at 5.57 ms (run 20261223T233831Z-scenario-world), where half of what is left is 1.22. The limit stays as written; step 3 gives its figure against both, and the parent weighs them.
- *500 µs:* prediction steps again every input the server has not answered, some 12 at 250 ms and 30 Hz. That is a sixteenth of the client's 8 ms a frame. The 12 is a choice: at 250 ms the client asks for a lead of eight ticks, and late frames add to it. So a long replay is held as well, under 3 ms, by the work it may take (section 8).
- *50 µs:* eight players at that are 0.4 ms of the tick's 8. Neither of these two bounds the other: a replay with one step of 60 µs and eleven of 10 passes the second and fails the third.

A pass is the turn of all 256 hunters, with the jump each asks for. Passes of today's step and of the new one alternate over the same bodies from the same starts. The new passes' p99 less today's, over at least 10,000 of each, and the p99 of the paired differences are both taken, and the larger is held to the limit.

### What a sweep may cost

**At most 0.19 µs at p99, on untouched and on edited ground. At 0.38 µs the task stops.** Written before any bench ran. The step is made of sweeps, so this shows first whether the limits can be met.

The hunters' limit leaves 1.3 ms / 256 = 5.08 µs a turn. The prototype counted 10 to 13 sweeps in a hunter's *step* at the mean. That count leaves out the jump it asks for first, which walks the same two legs over again. Read from the code and not counted, that makes a *turn* about twice as many.

| | untouched | edited |
|---|---|---|
| sweeps a hunter's step, mean (rough / calm) | 13.4 / 11.9 | 12.0 / 10.4 |
| sweeps a turn, taken as twice that (rough) | 26.8 | 24.0 |
| the hunters' limit gives, µs a sweep | **0.19** | 0.21 |
| sweeps a player's step, p99 (rough) | 71 | 77 |
| the single step's limit gives, 15 µs over that | 0.21 | **0.19** |
| the hunters' limit on the step alone, without the jump | 0.38 | 0.42 |

- A replay whose 12 steps are all at their p99 gives 167 / (12 · 71) = 0.20, and 0.18 edited. That is the worst case and not its p99, so it is reported and binds nothing here.
- The bound gives the sweeps *all* the time there is. Over it, the limits cannot be met with these counts. Under it, nothing is proved but that step 2 is worth writing.
- The counts are of the prototype's rules. The rulings in sections 2 and 4 may add sweeps, and step 3 counts them again.
- Today's own step is not credited, as nobody has measured it alone on the reference machine. On gpc21 it was under 1 µs a hunter.
- *Expect it to be close or over.* On gpc21, loaded, the prototype's whole turn came to 0.23 to 0.31 µs for each of these sweeps on untouched ground and 0.44 to 0.61 on edited.

## 1. What a box meets

| Voxel | Solid |
|---|---|
| marked whole | its cube |
| marked empty | nothing |
| unmarked | the part of its cube where the field's depth is above zero |

The field is linear in each of a cell's six tetrahedra, so an unmarked voxel's solid is at most six convex pieces, each cut by one plane. At a seam each voxel follows its own row of the table: a natural voxel beside a dug one ends in a cut face. A cell lies within one chunk and both chunks compute the border's nodes from the same seed, so a chunk border should be no seam at all (inferred).

**A body overlaps the ground** when its open box and a piece share volume, so a box that only touches is clear. For one tetrahedron the question is the greatest depth on the box clipped to the voxel (or to the whole cell where nothing in it is marked) and to the tetrahedron. The tetrahedron only orders the three coordinates, so the greatest depth lies at a point whose coordinates are all bounds of the clipped box. It is found in a few integer operations with no rounding (`most` in the prototype's `body.rs`). *Checked:* two million random cases agree with a brute search.

**A sweep** along an axis asks the same question of the volume the box newly enters. That volume only grows with distance, so the first contact is exact. It answers how far the box gets and which face stopped it:

- a *cube's* side;
- a *cut*: the side of a voxel or cell, with natural ground right behind it;
- a *facet*: the field's own plane, with its gradient.

A cube and a cut bear a body whatever the field does behind them. Only a facet is asked how steep it is. A tetrahedron's plane is told only where what the box enters there shares volume with the tetrahedron: one that is touched along an edge or at a point has the depth of the one that is entered, and not its slope. Of several met at one distance, the first of these is told: a cube, a cut, a facet within the limit, a steeper one that faces up, any other. Of equal ones of one rank, the first in the walk's order is told: cells low to high, then voxels, then tetrahedra. That order is therefore part of the answer, the same in the step and in a replay. *Checked:* the floor of one dug room bears at the same height in solid ground and in cells whose field there is at 70 degrees, upright, and facing down.

Why nothing passes through or sinks in, at any speed: a move ends at the largest whole distance whose entered volume is clear. If the box was clear before the move it is clear after it, and every move of the step is such a sweep. Speed only makes the volume longer. *Checked:* no overlap in 8.2 million ticks on the trial's rough and calm fields, untouched and with 20,000 edits each, nor in 2.4 million in a foam of random nodes, throws of up to 64 m/s an axis among them. That a body is clear does not say which side of a thing it is on: 64 m/s stops at a wall one voxel thick, and that check fails when the sweep looks only at its end. The like check of a fall onto one voxel did not fail with that fault, as the body still overlapped the voxel where it ended. Step 1 has to make one that does.

A sweep is asked only of a box that is clear. A body that starts inside the ground (an edit raced it) is held only by what it would newly enter, so it can leave and cannot go deeper. Where it is held, what the sweep tells of a face means nothing beyond that it does not move.

*Alternatives.* Sampling points of the box is cheaper but passes thin slivers and edges, and no density of samples is a proof. Sweeping along the slanted path, or a general convex solver, needs divisions and tolerances, and tolerances are what makes a body stick or sink. A capsule or a single foot point changes what fits through a gap and says nothing of the box, which is what this task has to show.

## 2. Standing (built in step 2; a fall's way in step 4a)

**A body is borne where the way it would slide is no steeper than the limit.** One rule for a facet, a wedge, a gully and a groove along a wall. It asks place and ground alone, never speed or the length of a tick. The step sets `grounded` by it, a jump needs it and a mob's promotion asks nothing else, so the three cannot disagree (L-6FAJBNIF3TNMU2FA is what happens when they can). A jump goes by what the tick before found under the body, as in today's game (`walking` in `core/src/movement.rs`), so a block taken away in between gives one jump more.

- A gully whose sides are steep but whose line runs down gently is ground: a body stands, walks and jumps there, and that is meant. One whose line is steeper than 50 degrees is a slide.
- A closed wedge has no way down, so it bears.
- It follows that a wall across a steep hillside makes a path along its upper side, wherever the groove between the two is within the limit.

**How it is asked.** A sweep down that meets a cube, a cut or a facet within the limit settles it, and a sweep already made that did so is not made again. If what is under the body is only steep, it is let down by 1/64 m and turned along what it meets. A frictionless slide down a line at angle *a* sinks by sin² *a* of the fall, so the body is borne when it lies on something and sinks no more than sin² 50° = 0.587 of it.

### The fall and its question (built in step 4a)

**The whole body goes down the line in straight pieces, each so short that its staircase of lift, way and drop stays within a grain of the line.** Sweeps go along axes, so a slanted way is a staircase, and all that matters is how far it strays. **A body stands or comes down; there is no third case.** The tick's fall and the question of bearing share the same loop (`Walker::fall` and `Walker::piece` in `step.rs`), over at most three held faces (`slide.rs`).

- *Grain and piece size:* a fall begins at 1/64 m so it begins as the question does, grows fourfold up to 1/16 m whenever a piece spends at least an eighth of itself (a longer grain would meet a roof the line passes under), and never strays by more than a quarter of the body's height so half of the lowest body (0.1 m) stays clear to ask with. Where cutting a piece to fit its room leaves no unit down, the least piece moves one unit on each axis the line goes along, keeping steep slots (up to 89.96 degrees) descending instead of hanging.
- *Roofs and the question in doubt:* the whole body lifts by what the staircase needs, except that under a roof the feet alone may make up at most 1/1024 m (1,024 units) over the head — refusing any gap more than a millimetre too low for the body — and at the fine grain (1/1024 m) the feet go first by up to that crawl so a touching roof does not wedge a body in a steep slot. When a coarser piece is stopped, a one-unit probe with the head lowered to the line checks whether only a raised head met the obstacle; if free, the face is not held and the grain drops to 1/1024 m, passing hung ledges that fit without forgiving higher faces that lean alike.
- *Faces, stops and what is left:* when nothing is under the body the rest falls straight instead of being dropped, and held faces are forgotten once it falls clear by more than 4 units or when the way stops more than 16 units from where faces were last held anew (keeping falls in parts consistent and letting bodies under low roofs come to stand). When a piece is stopped mid-way, both axes and the drop keep the same share — projected onto an upward-leaning face's plane — so the free axis does not stray off the line; a piece that would end higher is undone, as footing is read from how far the body sank. All pieces of a fall together stay within max(F/2, 1/64 m) + 2 on each axis, which section 7's reach counts on.
- *Work bounds:* the question ends after 8 pieces or once it has sunk past the limit; a tick's fall ends after 8 consecutive pieces that spend under an eighth of themselves (preventing thousands of sweeps on a level edge) or past the tick's 384-sweep cap once one piece is made (section 8).

**What bears the body.** The question answers yes if the body lies on something within 2 units (a rounded slide's slack) and one of these holds:

- *it did not get one unit lower* (a level edge or a roof step with no unit of room), after sweeping one unit down whenever the question ran out of pieces with nothing known under the body, so exhausted work does not bear over a free unit of air;
- *it did not run out, and sank by no more than sin² 50° of 1/64 m* (work that ran out is no footing by itself, or near-vertical steep slots bear);
- *it ran out, sank by no more than that, moved along x or z, and the way it got (with 16 units of rounding slack over eight pieces) is no steeper than the limit* (gentle edges on strewn ground where the question exhausts its pieces).

**The tick.** After a fall of 1/64 m or more that lay on something at its start and got no unit lower, if the end is not borne the body goes back to that start, asks bearing there, and if still not borne takes the question's own 1/64 m fall. **So a tick that falls as far as the question reaches ends borne or at least one unit lower:** a question that says no has got lower itself.

**What the trial showed,** in slots of two faces of 70 to 89.99 degrees, with a roof 0 to 0.1 m over the head and with none, at 10 to 1000 Hz: every tick without footing ended lower. Where the slot's line goes down at 49 degrees the body stands. At 54.7 it stands only where one unit along each axis has no room, from faces of 89.96 degrees on and under a roof that all but touches its head. Without the feet first at the fine grain it stood under every step of such a roof, between faces of 70 degrees too.

- *Beside the trial before it,* each tick from the same state: none of 4.9 million on the patches differs, untouched, strewn and dug. On ground of random nodes 196 of 12.2 million do, most by the feet that go first: 103 that stood now go on down.
- *The grid's own limit:* between faces of 89.96 degrees whose line runs a little off an axis, one unit aside is 1,500 up. A line at 54 degrees was told as within the limit there, and the body stands.
- *Not settled:* on an edge that lies within the limit a body can be told as not borne, as the face it is told by is steeper (39.6 degrees in the one that was traced). It slides on along the edge.
- *Corners:* a fall may go round one that its straight line would clip, by at most the grain. A walk's two legs do so by far more.

### The look before it

**Asked first by laying out one turn of the slide (step 3b).** A fall of 1/64 m turned up to eight times was over half of what a dear step costs. The look works out the first turn in the fall's own whole numbers and asks the ground less: one walk over what the two ways along and the way down would enter, and a sweep down only where something lies in the last. So it is the fall's answer and not one near it, and builds with assertions ask both at every question and stop where they differ.

- *It holds one face.* Where anything lies in either way along, the turn comes to no unit, or a sweep down ends on a second steep face without having sunk too far, the turned fall is asked. A look that laid out more faces would have to say how far the body had sunk before it met each, and did not (a block 4 to 6 mm beside a body on a slope of 2).
- *What that hands on:* 91 of 18,920 questions of bodies roaming the patches, and every question in a gully.
- *Lying on something comes first:* a look down of two units, or the last way down where it ended here. Without it a body in the air beside a slope would be borne by it.
- *A fall that has sunk too far is answered,* as further turns only sink it further.

**A walking body follows the ground down,** by at most 1/16 m at a time, after each part of each leg. Put down only once a tick, it was off the ground in 51 of 60 ticks of a diagonal walk down 40 degrees. Where nothing is found within 1/16 m the leg is cut to the way the steepest bearing slope falls 1/16 m and asked once more, and if nothing is there either the body falls. A rising body moves along y first, as its wish to leave the ground comes before where it goes.

## 3. The step up (built in step 4b)

**The rule.** Every floor has a level: how many voxels it was built above the natural ground of its column, or dug below it (`Cells::levels` in `cells.rs`). Only voxels *whose middle the field fills* count as natural ground, so slivers never count. The level is asked of the voxels under the feet (each voxel looked up once within the reach), and the first row that fits is the only one:

| The voxel under the feet | Level |
|---|---|
| the field fills it, and the two voxels right above it are dug and were filled | −2 |
| the field fills it, and only the one right above it is dug and was filled | −1 |
| the field fills it, and the one right above it is not such a voxel | 0 |
| not filled by the field, and no whole cube: a sliver's facet | 0 |
| a whole cube not filled by the field, on a voxel the field fills | 1 |
| any other whole cube | 2 |

2 and −2 stand for two or more; a refilled natural voxel counts as filled again. Where a voxel needed to decide a floor's level lies in an unheld chunk, the level is unknown and no step is taken (sweeps still treat unheld chunks as solid). Where the voxels under the feet differ, a body stands on the lowest and steps to the highest (a mixed rim or stair tread otherwise leaks onto level 2).

A walking body that is blocked, and that the slope rule does not carry on, steps up once a tick onto something that bears it (`Walker::step_up` in `step.rs`), if one of these holds:

1. **By the count:** the level rises by exactly one from −1, 0 or 1, the rise is under two voxels, and content's `step_height` is at least a voxel (kinds with a lower `step_height` do not climb a cube).
2. **By the height:** the rise is at most `step_height`, the floor stood on, the floor stepped to or the blocking face is a cube or a cut, and the body is not stepping from level 0 or below onto level 2 (two are a wall).

From natural ground onto natural ground over a natural facet there is no step, only a slope.

- *Feet first and head room:* following section 5, the feet feel ahead by up to 1/16 m (clamped to the body's width; every validated body is at least 0.10 m wide, past 1/16 m) at just under two voxels (or `step_height` when under a voxel), with no preliminary lift of the whole body. Content holds `step_height <= height / 2`, so every kind that counts blocks is at least 1 m tall and one that does not lifts at most half its height; raising the feet alone up to one unit under the head always leaves a non-empty upper slice inside the body's own box, the sweep down clears everything below the old head, and a low lintel ahead alone is never met prematurely. The head rises only by the step's actual height and must clear both sides of the riser and the sweep over it (stepped tunnels and low roofs over rims).
- *Bearing:* asked of the full body at the landing by section 2's question, not read off the one face the feet met (a hole one deep onto a gentle crease of two steep faces bears a jump and must bear a step).
- *When the levels are asked:* skipped altogether when no cell within reach is marked (`Cells::marked`), so untouched ground makes neither level reads nor step sweeps; asked after the feet land higher and before head room and bearing, since voxel lookups cost less than sweeps. Never asked on a slope's lift, fall or way down: in all tables only two slope lifts ended on level 2 (at most 45 mm onto flush tops).

**Hanging blocks (settled: owner, sheet `hanging-blocks`, 2026-12-25).** The decision's own stop asked about any single block on gentle ground that holds a body with no facet past the limit in the way. Three approaches of some 6,000 for each body hit that case, at two blocks on the rough field at 24 to 26 degrees of lean (the prototype had met the same three). Both blocks hang over air beside a bank, as a block is placed against a side and need not stand on anything:

```
   A, counts as 2                         B, 1.27 m up
                   ____                        body      ____
  body  [######]  /  bank                       |  [####]|
  _____ [######] /                              |  [####]| bank
       \  air   /                               |   air  /
        \______/   0.3 m of air            _____|_______/   0.5 m of air
```

- *Block A* bridges a small trough. The voxel below it is open, so it stands on no filled voxel and counts as a second one, though its top is 0.08 to 0.40 m over the feet from one side and 0.66 to 0.73 m from the other.
- *Block B* sticks to a bank's side. Its top is 1.27 m over the feet, higher than two voxels, so no count lets a body up.

**The owner's answer: no — a block that hangs in the air, with nothing under it, counts as two and is not walked up.** Two blocks that stand on each other stay a wall; blocks A and B stay held as criterion 2's accepted exception. At 30 Hz a jump reaches 1.20 m (player), 0.65 m (bogling, zombie_1), and 0.27 m (gorehorn), getting a player onto A from both sides on the rough field itself (0.40 m and 0.73 m rise; from the high side, holding forward vaults 0.80 m over A and lands past it, while letting go of forward over A lands and stands on it), bogling, zombie_1 and gorehorn onto A only from its high side (0.08 to 0.32 m rise, not its 0.66 to 0.71 m side), and no kind onto B (1.27 m rise) from where the walk stopped it. The rejected alternatives (letting a hanging block count as one by height or unconditionally, which opens shelves and sills to a walk for three approaches of some 6,000) stand in section 8's table of what was not kept.

**What the trial showed,** with the real step on the patches' own fields, walking straight, no jump, as a range over the player and three mobs. The degrees are the land's lean without its noise.

| | under 12° | 12–28° | over 28° |
|---|---|---|---|
| one block stood on, rough | 100 % | 99.9 % | 97.5–97.6 % |
| one block stood on, calm | 100 % | 100 % | 98.8–98.9 % |
| two blocks stood on, both | 0 | 0 | 0 |
| row of ones, slid along, rough | 100 % | 100 % | 99.4–100 % |
| row of ones, slid along, calm | 100 % | 100 % | 100 % |
| row of twos, rough | 0.3–0.7 % | 1.1–6.0 % | 8.1–10.1 % |
| row of twos, calm | 0–0.4 % | 0–2.3 % | 3.3–5.6 % |
| hole one deep left, rough | 99.6–99.8 % | 98.7–99.2 % | 80.7–85.3 % |
| hole one deep left, calm | 99.9–100 % | 99.8–99.9 % | 89.0–90.5 % |
| hole two deep left, rough | 5.5–7.3 % | 9.5–12.9 % | 23.1–25.6 % |
| hole two deep left, calm | 0.3–0.7 % | 6.0–9.2 % | 22.8–26.8 % |

- *No step was given from the ground or below onto a second block.* The tables work out both sides' levels from the marks and the field by themselves, and agree with the step on every one it gave. The rule is asked of steps alone: every row of twos that was got onto was got onto along the slope, with no step in it.
- *Made by hand,* all as the rule says: a sill one block up is passed where the room over it is enough, and two up it is a wall. Stairs of blocks are walked up, one a tick, on treads of one voxel and of two. On a rim that is part ground and part block, the block is stepped onto only from where the count lets the highest of it. A hole one deep whose rim is a gentle crease of two steep faces is left, which the one face's answer refused. That holds along the crease's middle: 5 cm beside it the feet come down on one steep side, which bears nobody, and the step is refused.
- Contact is what stopped the step's own leg, or a probe after the tick. The tests go by the first alone.
- *Jumping out of holes one deep that hold a walk* (checked with the real walk and jump on both fields): under 28° with **one jump**, 32 of 36 players, 27 of 43 boglings, 26 of 43 zombie_1, and 10 of 61 gorehorns escape on rough ground (on calm: 3 of 5 players, 3 of 6 boglings, 3 of 6 zombie_1, 1 of 8 gorehorns); **jumping on and on** frees 33 of 36 players, 31 of 43 boglings, 30 of 43 zombie_1, and 8 of 61 gorehorns on rough ground (same on calm; remaining player holes sit behind steep rims, mob rims are steep or over their 0.65 m / 0.27 m jump). Over 28° (one jump / jumping on and on): rough 74.7 / 74.6 % of players, 60.5 / 59.0 % of boglings, 61.2 / 59.3 % of zombie_1, 15.0 / 13.6 % of gorehorns; calm 74.0 / 74.2 %, 64.2 / 64.5 %, 64.8 / 65.0 %, and 13.5 / 13.0 %.

*Alternatives.* No single step height does it: in the first round 0.6 m failed 27 to 31 % of single blocks, and 0.75 m still failed 3 to 7 % and let 3 to 7 % of twos through (not rerun). Counting as if the ground were cubes: natural ground itself climbs a voxel every other step at 27 degrees, so a block on a slope counts as two. Levelling the ground round a placed block changes what the owner said yes to.

This changes D-4DJW22T654YXHX4K, which goes by the rise.

## 4. Steep ground (built in step 2)

**The rule: over a whole walk the height gained is at most tan 50° times the way, and over any stretch of it at most 1/8 m more than that,** each with one unit (a millionth of a metre) more for each part that rises, as both ends of a part are rounded to the grid. The way is the two legs' lengths added. It does not say that a steep facet is never crossed: a narrow one is, when what lies beside it makes up for it.

The allowance is not carried over to the next part, so it adds up. A tick has at most 384 parts (64 a leg, two legs, 128 for the turn, and 128 for one more try, of which there are two kinds and never both), which is at most 0.37 mm a tick: 11 mm/s at 30 Hz and 366 mm/s at 1,000 Hz. That is a ceiling: a walk has a few parts a tick, as a part that gets less than a millimetre of a longer way ends its leg.

- *Going up:* a climb is done in parts that rise at most 1/16 m. Each is kept only if the body is borne where it ends (section 2) and has risen by no more than tan 50° times the way it went, with one unit for the rounding of both ends. Otherwise half the part is tried, as what rose too fast may lie further along than a shorter part reaches: a walk on the calm patch stood a few centimetres before a steep piece, on ground within the limit. A part that cannot be kept makes the facet a wall. So does a part that gets less than a millimetre of a longer way, for this tick: a body squeezed into a corner got on by less each time, and one step took several hundred sweeps to move it a hair. The wall is then the face that cut the crawl's parts short, not the one the walk first met: that one can be a slope within the limit before a steep side, and what was left was turned along the slope, so the body crept a centimetre a tick instead of sliding along the side.
- *A climb with the feet raised (section 5).* The body goes along once, for up to four parts, and lets its feet down at the end of each. A rise, a way and a way down for every part cost twice the sweeps.
  - *Each part is tried as above,* a whole part and three halvings, afresh after each one kept. Shorter or longer first tries change where a walk's parts end, and with it which walks stand.
  - *The higher way passes what a way at a part's own lift is stopped by.* Where the ground stands higher at a part's end than that lift, and when the last try is refused, such a low way is swept: what is halved next is how far it gets, and what it meets is what the walk is turned along. Without it a body was held 8.5 mm before a steep strip for good, and 8 walks in 1,000 that end at one corner of the rough patch stood there.
  - *A part of less than a millimetre ends the leg, once kept,* as a longer way's parts get shorter each time under a roof that closes in or in a corner. It is kept all the same: it can be what gets a body out from under.
  - *A leg may rise in at most 64 parts,* counted as they are kept, whatever number one way along holds. The rounding above rests on that.
  - *Nothing refused is remembered.* In a gully the side that stops the leg across is also what the leg along it lies on, so its slope alone says nothing of another way.
  - *What is left:* a body pressed on a facet past the limit goes round a cycle of a few places, tick for tick, in some walks. Which ones depends on where the parts end, so each way of trying parts has its own (STATE.md has the counts). Only a memory of the ticks before would end them, in the state, the wire and the save.
- *Where a climb begins:* at any facet that faces up. The prototype began one only at a facet within the limit, which would stop a body walking up a gentle gully at the gully's own side, against section 2.
- *Along a wall:* the two legs go first, x and then z. Whatever stopped one is a wall, a heading that the walk may not go into: a facet's or a trunk's own, and else the leg's. What is left of both goes along the longest level line that enters none of the walls met so far, both axes at once with the feet drawn up, for one after the other would leave the slope or run into the face again. Each thing it meets there is one wall more, and the walk is turned anew from its own first push, at most four times. The things that stop a leg along an axis turn nothing. (Until 2026-12-28 one facet was named and what one leg had left was turned along it: `facet-body/slide.md` on the shelf has what that held, the rules tried beside this one, and what stays held.)
  - *Shut in:* where every line enters a wall, each wall's own line is tried by itself, one axis after the other, as a wall is held as if it had no end and a facet has one. A body that still got no further the way it walks stays where it stood, so nothing trembles in a corner.
  - *Staying on:* a walk that got on by a quarter of its way isn't turned off what bears it for the rest. One that came loose with less tries its whole way again along the steep things alone, and keeps that if it gets further.
  - *The climb:* no turned part may end higher over where the walk began than the limit times how far it is from there. Each part by itself is within the limit, but turned from one near-upright face to the other they add up to height and to no way. A part that goes back without rising is asked as well. The way of a body that came off is not.
  - *Speed:* on the ground what was turned keeps its speed: a walk's speed changes on each axis by itself, so a speed cut to the line never gained the walk's share of it, and a body pressed 20 degrees off head-on all but stood. Off the ground a body keeps the speed it has, so that is turned along the line, and is nothing where the walls shut it in.
- *Going down, falling, jumping:* a body that is not borne falls, and the facet turns the fall into a slide until something bears it. The part of the fall that goes into the facet is lost, and no speed is turned upward: a face that leans back would otherwise throw a fast walk up it, past the limit. A sliding body cannot jump. A jump from good ground may cross a steep piece, and lands on it as a fall does.

**Why 1/8 m, and not the 1/16 m of a part.** A stretch can begin and end inside a part, and each of the two may be all rise. Take gentle ground, a piece at 60 degrees that rises 0.04 m over 0.023 m, 2 mm of level, a second such piece, and gentle ground again. If one part ends on the 2 mm and the next begins there, both are kept, and the stretch from the foot of the first piece to the top of the second rises 0.08 m over 0.048 m, which is 59 degrees. To hold every 1/16 m of rise to the limit, the step would have to measure across parts and ticks and carry that in the state, the wire and the save, for a difference nobody can see.

As the crow flies a diagonal can rise 1.41 times as much, up to 59 degrees, though only over a run of such narrow pieces.

**Why the way is measured at all.** The highest ground under a box is a maximum of heights. Where every facet bears and nothing is cut, each changes by at most tan 50° a metre, so their maximum does too. The converse does not hold: a walk within the bound may still have crossed a steep facet. Without the measure, lips of steep facets were climbed in the foam at up to eight times the way along. *Checked:* none of 7.4 million lifts broke the bound for one part.

*Also checked:* a strip of 55 degrees that is 2 m wide is not climbed, though none narrower was tried. A leg of 0.9 m in one tick gets onto one cube and not onto two. A passage at 45 degrees with 0.02 m to spare is walked up and down as fast as open ground.

Both bounds are tested on the cell of the review (corner heights 0, 3, 1.5 and 3 m), after itself, and on ground of random heights.

The comparison needs neither angle nor root. The depth's gradient is three differences of nodes, and a facet is within the limit when it faces up and `(gx² + gz²) · 65536 ≤ T · gy²`, where `T` is the tangent squared times 65536, rounded: 93,080 for 50 degrees, right to about a ten-thousandth of a degree. Content states degrees. The server turns them into `T` once and sends `T`, so no client computes a tangent.

**How often a walk was held up.** Straight walks of 4 s without a jump, slower than a tenth of the walk for 0.7 s on end:

| steepest land on the way | rough, player | rough, mobs | calm, player | calm, mobs |
|---|---|---|---|---|
| 12–24° | 3.9 % | 0.4–1.5 % | 0 % | 0 % |
| 24–36° | 5.8 % | 1.2–3.7 % | 0 % | 0 % |
| 36–48° | 16.3 % | 5.1–10.7 % | 2.5 % | 0.6–1.3 % |
| 48–60° | 21.2 % | 7.0–12.9 % | 15.1 % | 5.9–10.2 % |

The last thing that stopped them was a facet past the limit on all of the calm ground and in all but 13 of 804 on the rough. Only that last stop was recorded, so this does not show that no walk is held up where every facet near it is within the limit. Nor does it show that the field is too rough: the terrain and this rule hold a body up together.

A walking body keeps its level speed uphill, as it does on steps today, so at 50 degrees it moves 1.56 times as fast along the ground.

## 5. Tunnels, roofs, edges and gaps (built in steps 2, 3b, 4a and 4b)

A roof is a facet that faces down, met by the same sweeps: it stops a jump, limits a lift, and is a wall to the head.

**One rule for every move that rises (the climb and the step up): only the feet are raised, never the head.** The body draws its feet up into its own box, goes along, and lets them down. The head takes only the height the body keeps, and has to have room for that. So nothing is met that the body's own way does not pass, and there is no wall that stands only up there. No part of it is a sweep up beforehand, which is why the same rule makes the climb cheaper.

- *How far:* in a climb, the feet alone by at most three quarters of the body's height; in a step up, up to one unit under the head, with no whole-body lift beforehand. Content holds `step_height <= height / 2` and width to at least 0.10 m (past 1/16 m), so a kind that counts blocks is at least 1 m tall and one that does not lifts at most half its height: the probe always stays inside the body's own box, the way down sweeps everything under the head, and the head is asked only for the rise that is kept.
- *The box at its full height has to fit all along a part, and not only where it ends.* Its topmost layer is swept up from the whole of the part's way. Under a lintel the trailing edge can be past it by the part's end, and the head went through it on the way.
- *A fall's turn does not draw its feet up* (step 4a). Its way comes down, so it needs no lift but for the staircase, and that is taken by the whole body in short pieces (section 2).
- *When the head is asked:* once a part rose and is about to be kept, first over the whole way and only then part by part. Asking before costs a sweep for each climb that comes to nothing.
- *Under a roof* a part is as long as the room of its own way allows. Giving up at the roof holds the body fast in a narrow passage. Where no part is left the leg ends, turned along the roof if it comes down along the way, and else along the ground. Turned along the ground before an overhang, a body stood for good.
- *The head is never lowered.* A roof that comes down with the ground would let it through a place 5 mm too low for it, as there is room again where the part ends.
- *What it settles:* a walk that stopped under a block it had room to go by. (A fall in the air that a raised head held against a wall for good is settled by section 2's question in doubt.)
- *What it does not:* a body between a floor and a roof with no room for its own height still has no room.

- A step needs room for the body raised by the step on *both* sides of the riser. In a stepped tunnel 2 m high a body of 1.8 m does not get up a voxel. Cubes do the same today.
- Cliff edges need nothing special: a corner on the edge bears the body, as today.
- A gap is passed exactly when the box fits. There is no skin any more, so a player 0.6 m wide enters a gap of 0.6 m and not one of 0.5 m.

*Checked:* on untouched ground none of 12,000 roaming bodies ended where it could not leave. On ground strewn with pits 1.5 m deep, 14 players and 1,113 mobs did. A probe along the four axes found no side of theirs open or lower than their jump, which does not prove them shut in.

*Open cases:* the trial's rough cave (a stepped 2 m tunnel, a 0.65 m rim under a 2.5 m roof, and the calm patch's overhang are tested in step 4b).

## 6. Numbers

| Quantity | Type | Why |
|---|---|---|
| node depth | `i16`, 1/256 voxel | what the field is rounded to already; ±128 voxels, clamped to the type's whole range (the prototype clamped at ±32,000) |
| lengths and places in the step | `i32`, 2⁻²⁰ m (0.001 mm), from the body's own chunk | a cell is 2²¹ of them |
| depth on a box | `i64`, 1/256 voxel times 2²¹ | products of the two above, exact |
| slope | `i64` | exact, section 4 |
| velocity | `f32`, as today | acceleration and wishes are today's arithmetic |
| the state's position | chunk and `f32` offset, as today, always a multiple of 2⁻²⁰ m | a chunk is 2²³ of them, so an `f32` holds each exactly |

A tick turns velocity into a whole distance once per axis, by cutting off the fraction. From there to the new position nothing rounds, so the order of arithmetic cannot matter. The wire already sends the body exactly, so it stays as it is.

**Slow movement and fast ticks.** Each tick loses less than one unit an axis, which is under 0.03 mm/s at 30 Hz and under 1 mm/s at 1,000 Hz. A speed that moves one unit a tick still stands still on a full diagonal, where each axis gets 0.71 of it. So content is refused at load unless a walk, a climb and a flight at full input move at least √2 units a tick: then the larger axis moves at every heading (0.00135 m/s at 1,000 Hz). A fall's first tick has one axis and has to move one unit. A partial input below that may stand still. Carrying the remainder instead would add three numbers to the state, the wire and the save, for speeds nobody can see. *Checked:* along an axis at 0.05 and 1 m/s; the diagonal is step 2's.

**One convention, for marks, collision and `stands_in` alike:**

- *Zero:* a depth of zero is open. A voxel is filled when the depth at its middle is above zero.
- *Depths:* a node's depth is rounded down to 1/256 voxel once, where it is made. Marks, slivers, owners and collision all read that number and never the field's own.
- *A box:* a kind's radius and height are rounded to the nearest unit once, at load. The step, the reach, `stands_in` and prediction all take the box from there.
- *Touching* is not overlapping, for `stands_in` as for the step.
- *A position from elsewhere* (a save, a spawn, a grant) is put on the grid when it enters, and then asked whether it overlaps.

*Checked:* the marks' rule and the collider's agree on all 63 million middles of each field, and on level ground that puts middles at exactly zero.

**The skin goes.** It kept a rounded sum from ending inside a face, and no sum is rounded now. `off_the_seams` loses its reason with it.

**Depths** are kept per chunk as its own 5×5×5 nodes, 250 bytes, borders included. A cell then never waits for a neighbour. The copies cannot drift apart, because an edit marks voxels and never changes a node.

**Edits.** One act marks up to seven voxels: a dig takes its slivers with it, and a placed block makes the ground under it whole. Prediction has to lay all of an act's marks over its replay, or none, and must get them from the same function as the server. In this task the overlay is a test's; the client's is slice/faceted-ground's. A placed block's ground may rise by up to a quarter of a metre into somebody's feet, so the judge must ask `stands_in` of every voxel an act makes whole.

*Alternatives.* `f32` planes need a tolerance and one fixed order in every caller, which is what L-6FAJBNIF3TNMU2FA warns of. `f64` moves the problem without ending it. Fixed-point velocity as well would be tidier, but would change the wire and content for no fault anyone has seen.

## 7. The reach of a step (settled in step 3)

A body may only be stepped where all it can read is held, so what it can read has to be bounded before it moves. `facets::Reach` works the bound out from a kind's content and the tick rate alone, and the step gathers its cells within what its own tick can read of it.

**The step holds a velocity to what the bound assumes.** A state can hold more than its kind takes itself to: a slide turns a fall into level speed, and a change of mode carries a speed over. Unheld, no base kind would fit the cells that can be gathered.

- *On the ground* each level axis keeps at most the walk, and a fall begins with one tick of gravity. **This changes how a body moves:** one that lands fast from a flight or a slide is at walking speed at once, where today it brakes over some ticks.
- *Off the ground* each level axis keeps at most the fastest speed of any mode, or half the terminal speed where that is more: the most a slide turns a fall from rest into within one face. A longer slide would gain nearly all of its fall, and is held there.
- *Up* at most the fastest jump or climb of any mode. *On the ground* a state brings none: only the jump the tick makes rises. A saved state can be grounded with a speed upward, and it would rise past the room that has the apex in it.

**Outside a tick** one thing is asked, whether a body is borne where it is (promotion). It reads within 1/8 m of the box, which every tick of every kind has, and not within a tick's bound, which the look is longer than for a kind that hardly falls in one tick.

**The jump is asked as today's is** (`jump_clears_step`): from where each layer of voxels above the feet begins, lowest first, so a low opening under a high apex is found. Facets may let a body by only at a height between layers, so it asks last from the apex or the roof itself. Only what stopped a leg is jumped: a leg that ran out of its parts has met nothing.

What a tick reads past the box:

- *To each side, on the ground:* both level ways added, as what one axis has left may be turned onto the other; half the fall; a voxel; and 1/8 m for section 2's look and the rounding. *Off the ground* a wall turns one axis' way onto the other, and the body goes no further along either than its longer leg: that, plus half the fall and 1/8 m.
- *Half the fall sideways* is what a face at 45 degrees turns. A crease could turn more over several turns, so the turns of one fall are held to it along each axis. The short look of section 2 is held to its own length instead: it lies within the 1/8 m, and held tighter it found a body borne in a crease that lets it go.
- *A turned fall* goes over what one axis would enter by at most the fall, or a face that is all but a wall would ask for any height.
- *Below:* the fall; on the ground also the way down at the limit along both axes, the parts of the legs that end short of what they drop, and two voxels.
- *Above:* the rise or the fall, whichever is more; on the ground the way up at the limit, then the step or, where it is more, the jump's apex.

**Every mode** reaches the walking step through the speed it brings, and step 5 builds climbing, flight and fly-through over the same facet sweeps (`facets::step_actor`, `replay_actor`, `step_jumping_actor`). **The ladder's ray** is a line and gets an extension of its own (`Ray`), as cells for a box of 5 m each way would not fit; `walks_on_facets` holds both the ray and the ladder's rung reads to the chunks held around the body.

**The base set, at 30 Hz,** in cells walking, falling and rising: every kind takes 3 by 4 by 3, 4 by 4 by 4 and 3 by 3 by 3. The falling one is the most that fits the 64 cells, and it is the half of the terminal speed that decides it.

**The ground counts what is asked past the bound:** outside is solid in play and fails a test. Sweeps, overlaps, level reads (`Cells::natural`) and cell-flag reads (`Cells::marked`) all go through the same bound, and `Reach::room` keeps room up to `y + 2` for bodies under 0.25 m so level queries never reach past it.

**What a kind has to be to walk on facets** is one function, `facets::walks_on_facets`: its step's cells fit, they lie within the chunk held around a body, its walk and every mode's speed move it at every heading (section 6), and its first fall is a whole unit. Each refusal names the entry and what is wrong. No kind walks on facets today, so nothing calls it at load: **slice/faceted-ground does.** `StepBox` and what the server waits for take the same box there.

## 8. Cost

Counts of the prototype, 256 bodies walking 60 ticks each. A hunter's are of its step alone, without the jump it asks for:

| a step | rough | rough, edited | calm | calm, edited |
|---|---|---|---|---|
| sweeps, player: mean / median / p99 | 18 / 15 / 71 | 15 / 11 / 77 | 17 / 15 / 37 | 13 / 9 / 37 |
| sweeps, hunter: mean / median / p99 | 13 / 12 / 68 | 12 / 9 / 71 | 12 / 12 / 36 | 10 / 9 / 32 |
| different cells, hunter: median / p99 / most | 4 / 8 / 11 | 4 / 12 / 12 | 4 / 8 / 12 | 4 / 10 / 12 |
| tetrahedra, hunter: mean | 120 | 302 | 98 | 246 |

Times on gpc21 at a load of 50 to 60, in µs. **They judge nothing. They are a warning.**

| | today, median / p99 | rough | rough, edited | calm | calm, edited |
|---|---|---|---|---|---|
| 256 hunters' turns with the jump | 143–243 / 241–425 | 1,589 / 2,414 | 2,729 / 4,470 | 1,900 / 2,189 | 3,271 / 4,386 |
| a replay of 12 | 4–5 / 12–13 | 43 / 207 | 59 / 359 | 49 / 150 | 72 / 287 |
| a player's step | under 1 / 1.4–1.6 | 3.3 / 20 | 4.3 / 33 | 3.7 / 15 | 5.3 / 30 |

**What step 4 adds,** by the bench's counts, sweeps at p99, nothing standing in before and the real step up in the trial:

| before / with step 4 | rough | rough strewn | calm | calm strewn | gully |
|---|---|---|---|---|---|
| a player's step | 75 / 76 | 75 / 85 | 75 / 75 | 71 / 78 | 1,028 / 388 |
| a replay of 12 | 858 / 861 | 837 / 953 | 802 / 808 | 778 / 844 | 9,648 / 4,656 |
| a hunter's turn | 47 / 45 | 49 / 52 | 45 / 45 | 41 / 44 | 1,028 / 388 |

Asking after a step up what bears the body, and not the one face, is 2 of a strewn step's sweeps and up to 28 of a replay's.

*What that foretells on the reference machine,* at the dearest patch:

| p99 | the last run | foretold, in proportion to the sweeps | at the dearest sweep of that run, 0.575 µs | limit |
|---|---|---|---|---|
| a step, µs | 32.5 | 37 | 49 | 50 |
| a replay of 12, µs | 335 | 381 | **548** | 500 |
| 256 hunters over today's, ms | 0.88 | 0.93 | | 1.3 |

**The dearest price disproves the forecast that was written down for the trial,** which was that a replay stays under 500 at that price. Step 4 goes on all the same, because the last run's own replay cost 0.40 µs a sweep: the dearest price would have foretold 481 where 335 was measured. So the proportion is what is foretold. It is no pass, and the run after 4b decides. The levels are not in it: a replay asks for up to 168 voxels at p99, each looked up once and far less than a sweep. *What disproves the new one:* a step over 41 µs or a replay over 420 on strewn rough ground, a tenth over what is foretold. Then the levels or the pieces cost what the count does not see. Over 50 or 500 step 4 stops, whatever was foretold.

**The cap on a tick's sweeps: 384** (built in step 4c, `cells::CAP` and `Walker::over` in `step.rs`), the smallest round number that ordinary ground does not reach. One counter serves the step, the bench and the replay's bound (a look counts as one sweep, reset at the start of each tick), so nothing drifts between them. Past 384 sweeps a walking tick starts no new leg (the loose straight leg included; rising jumps stay untouched), climb part or step up and makes at most one more piece of a fall, keeping its parts and its speed and dropping what is left of its way without treating it as stopped (so a capped tick asks no spurious jump) before settling clear; the jump's question itself stays ungated.

- *Overshoot ceiling:* a tick finishes the operation it was in and settles; asserted centrally in `cap_tests.rs` at every 30 Hz step (`step_counter_matches_watch_over_every_walk`, `capped_walks_compared` including warm-up, and `gully_held_probe` including follow-ups), with an executable universal-ceiling test at 30 Hz and 10 Hz (`a_capped_step_with_footing_removed_stays_within_the_universal_ceiling`) and jump probes and rising jumps budgeted apart:
  - *Airborne falling:* at most **458 sweeps** (`+74` past 384: `<= 383` before crossing + `7` in-flight `piece` + `68` settling `borne`; the `far >= PROBE` fallback is unreachable because `nowhere == TURNS` stops a zero-sink fall at `<= 64`, so crossing `CAP` proves `sank > 0`).
  - *30 Hz unedited ground (`step`):* at most **733 sweeps** (`+349` past 384; base gravity 24 falls `27,962 >= PROBE = 16,384` units, so the grounded-to-loose fallback is reachable: `<= 383` + `73` for a turn's part that comes loose, with no loose second leg after Fix 1 [`-1` sweep] + `277` loose settling [`8` capped `fall` + `68` `borne` + `68` fallback `borne` + `65` `fall(PROBE, true)` + `68` `borne`]; a grounded `!loose` path stays `<= 522`).
  - *Universal / edited ground (`step`):* at most **801 sweeps** (`+417` past 384: `<= 383` + `73` for a turn's part + `68` leading `borne` + `277` fall and fallback).
  - *Jump allowances (apart from `step`):* `jump_clears` `<= 383 + 73 + 3 * (apex_layers + 1)`; 30 Hz `step_jumping` `<= 733 + 3 * (apex_layers + 1) + 71`.
  - The highest seen across 3.2 million ticks is **469** (`+85`, in the gully).

*Shown walk by walk* on six seeds (`1, 7, 11, 23, 31, 47`, `STATE.md`): each walk once with the cap and once without, and place, speed, footing and the jump's answer compared in every tick.

| | walks | ticks | the most sweeps (uncapped / capped) | ticks ≥ 384 | walks that part | of them behind |
|---|---|---|---|---|---|---|
| untouched | 9,600 | 999,012 | 204 / 204 | 0 | 0 | 0 |
| strewn | 9,600 | 1,047,937 | 362 / 362 | 0 | 0 | 0 |
| holes dug in steep ground | 9,600 | 1,081,616 | 592 / 424 | 21 | 3 | 0 |
| the gully | 720 | 86,400 | 6,094 / 469 | 85,332 | 718 | 1 |

- *The holes* reach it now and then, and that is accepted: such a tick is short and the next goes on.
- *A way out to the side* after a dear first leg is found: up the gully to a wall across it, with an opening beside the wall, a body gets out with the cap on headings 13 to 57 degrees off the gully's line. Without the cap it swings between the sides and never gets that far.
- *What it does not do:* make the gully cheap. A step there is still some 170 µs, and 256 hunters in it some 44 ms (80 in the last run). Most of that is the question whether the body is borne, after each part. **This stays open,** for slice/faceted-ground's own measuring.
- *Held walks in gullies:* in the bench's gully 1 of 720 walks is held (seed 11, zombie_1, walk 30, yaw 13124 from `[5.1215, 5.62151, 2.0]`, 1.5 mm to spare: `0.036 m` in 30 s vs `28.066 m` without the cap; since the slide along walls of 2026-12-28, `9.508 m` vs `19.358 m`, so still short of half). Both rules tried to free it missed their disproof marks (table below). A follow-up probe of `player` and `zombie_1` at their own size across 12 gullies (sides 30/45/60°, lines 0/15/30/45°, 1.5–200 mm to spare; `STATE.md`, `/opt/coding/share/mork/facet-body/step4c-held-probe.txt`) disproved recommending that the cap stay as-is (`8/14,080` held at `>= 10 mm` on standing grounds, including `1` held all 30 s at `200 mm` spare where `borne` bounces between 60° walls at a 2 m cell floor wave; `7/5,888` at `< 10 mm`), though every tested case frees on a `0.5°–2.5°` turn and `7/10` free under `±2°` 2 Hz sway. A cure in the question of bearing between steep sides was tried and dropped by the owner (2026-12-28), as no place of the game's ground was found to need it (B-PBPNAPI6NS5TVLIL).

**A long replay is bounded by its work: 5,200 sweeps and not one more** (built in step 4b, `facets::replay`). 3 ms are 5,217 sweeps at the dearest price, which holds any frame under the budget only with the client's input ring (`REPLAY_RING` in `core/src/predict.rs`, the bound of 512 inputs; with the base set's lead of 15, roughly 30 inputs — a lead and as many missing frames — is what one expects, not a bound) beside it: a body standing against a wall makes only 4 to 5 sweeps a step, so 5,200 sweeps without an input bound span over 1,100 steps whose extra time beside the sweeps pushes the worst strewn replays to 3.86 ms on the reference machine (`step4b-rob1.txt`; a line laid through the 320 equal-sweep replays estimates that slope, and attributing it to cell gathering is a guess since the sweep mix changes with step count — on untouched rough ground on gpc21 the fitted slope even came out below zero). With `REPLAY_RING` beside the 5,200-sweep cap, whichever comes first ends the replay; once 5,200 sweeps are spent, further sweeps and looks stop immediately without reading the ground, the whole replay returns `None` so the client shows the server's word, and the replay's shared `Cells` counter is cleared on exit. Only `replay` sets this bound; the server's single-tick step does not.

- *When it is reached.* In the trial none of 14,400 replays went over. On the patches one in a hundred is thrown away after 112 to 126 whole steps or fewer, on dug ground after 53, and the shortest of all after 22. The base set's lead of 15 takes 1,671 sweeps at the most. In the gully 13 whole steps fit in with step 4c's 384-sweep cap (8 to 9 without it, 12 to 13 in tests): beyond that it shows the server's word.
- *For slice/faceted-ground to decide:* whether content's longest lead and the limit on stale input stay as they are, now that a replay may be given up before either.

| Choice | Saves | Costs | Verdict |
|---|---|---|---|
| Gather each cell once a step | most chunk lookups: some 30 visits become 4 to 12 | a fixed array on the stack, bounded by section 7 | step 1, from the start |
| A flag for each cell: all solid, all empty, mixed, marked | the nodes and tetrahedra of most cells, and the feeling for a step where nothing near is built or dug | 16 bytes a chunk, and a marked bit | step 1, from the start |
| Find the contact by the depth's tangents, not by halving | up to 20 evaluations a contact; the result is the same, as the two places beside it are checked | a division | step 1, from the start |
| Ask one unit on before the tangents | about a twentieth of a sweep: over half the contacts are with what the body rests on or moves up | an evaluation more for any other contact | step 1, kept |
| Say once for a box in a cell which of the six tetrahedra it has a place in, before any gradient | a seventh to a quarter of a sweep: most have none of it | a second statement of the order's test | step 1, kept |
| In a marked cell, ask the whole cell before its voxels | a tenth of a sweep on strewn ground: a voxel asks only the tetrahedra the cell's part of the box fills | one more test for each such cell | step 1, kept |
| Pool the greatest depth's three coordinates without a loop | about a tenth of a sweep | one branch for each way the three can pool | step 1, kept |
| Leave a marked cell at once where no voxel the box touches has anything to say, by the voxels' bits, and keep that walk out of the unmarked cell's code | a tenth of a sweep on strewn ground, a twentieth on untouched | a mask of the touched voxels | step 1, kept |
| Have the greatest depth compiled into its callers | a twentieth to a twelfth of a sweep | more code | step 1, kept |
| Keep each mixed cell's gradients, and which of its tetrahedra hold ground, from the gathering on | a twentieth of a sweep, the gathering counted | the gathered cells on the stack grow from 2.6 to 6.7 kB | step 1, kept |
| Make the same at a cell's first use instead | no more than at the gathering: the cells are asked often enough | 7.7 kB | not kept |
| Bound a tetrahedron's depth before finding it | under a fiftieth of a sweep: finding it costs hardly more | a second statement of the depth | not kept |
| Propose the tangent's place with a float quotient | a fiftieth on the reference machine as on the build host | a test that proposes wrong places | not kept |
| Do not ask again about a place the last tangent already showed clear | nothing on the reference machine | a flag | not kept |
| Ask the first unit before the whole way, so that one evaluation says both "filled" and "met at once" | a body at rest one evaluation of two | every other tetrahedron one more: a sweep a tenth to a seventh slower | not kept |
| Go through cells and voxel layers from the near side and stop at a contact | a cell for under a fiftieth of sweeps, a voxel layer for a sixteenth: a sweep is thin along its way | the order that decides between equal faces would have to be kept by other means | not kept |
| Answer the jump out of the step's own walk | a third of the sweeps of a hunter's step and its question, where few ticks jump | the two become one function, `step_jumping`, which walks a second time only where it jumps | step 3, built |
| Lay out one turn of the slide to ask whether a body is borne (section 2) | by the count, a step's p99 on the patches from 99–113 sweeps to 77–81, a replay's from 1095–1250 to 850–952 | a second reading of the ground beside the sweep, counted as one sweep and dearer than one; in a gully both are asked, 900 sweeps to 1,028 | step 3b, built |
| Lay out the whole slide, six faces | in the set before the mends, a step's p99 from 121–131 sweeps to 76–84 | it called a body borne that slides, and its agreement with the fall could only be sampled | not built |
| Climb with the feet raised, once along for up to four parts, a whole part and three halvings (sections 4 and 5) | by the bench's count, a step's p99 on the patches from 121–131 sweeps to 99–113, a replay's from 1255–1407 to 1095–1250 | a walk's parts end elsewhere: of 38,400 walks in pairs the new step stands for good 58 times where the old gets on, and the old 33 times where the new does | step 3b, built |
| Three lengths, each a quarter of the last | on the step as built, a step's p99 on the calm patches from 81 and 77 to 92 and 87, a replay's from 872 and 850 to 943 and 931 | in pairs on twelve seeds, the player stands for good where today's step gets on 62 times to 29, and 191 walks end behind where the halvings have 122 | not kept |
| Two lengths and not four for a leg that has got on | by the count, a step's p99 down by 26–31 sweeps and a replay's by 260–320 | in the same pairs, half a metre or more behind 465 times and not 122, and 84 stands for good and not 58 | not kept |
| Take back what a turn along a wall gave | a body that is shut in climbed a little and fell back, over and over | | built on 2026-12-28, for a body that is shut in |
| Four halvings | half of that | none seen; over 167 µs for a replay on strewn rough ground, by the count | not kept |
| Walk down in parts after one way along | nothing on the patches; it is there for the gully, which gets a cap anyway | one more way for a leg to go on | not built |
| Raise only the feet in a fall's turn | nothing: it was there for the fall that hangs | nobody asks for the body's height between the ends of the turn | step 3b, built; step 4a replaces it |
| Ask for room over the head only for a part that is kept | up to 14 of a replay's sweeps at p99 | none | step 3b, built |
| Lower the head under a roof that comes down with the ground | the gully's step from 197 sweeps to 20 | a body goes through where it does not fit; to ask of every place between costs what it saves | not kept |
| Do not climb a facet again that refused a climb this tick | up to 17 of a replay's sweeps at p99, on strewn calm ground | a diagonal walk stands in a gully | not kept |
| Fewer lengths for what a wall turned | nothing at p99 | | not kept |
| Turn a fall in short straight pieces with the whole body (section 2) | nothing, by the count: a step's p99 as it was | more pieces for a long slide, which is rare | step 4a, built |
| Ask a turn of a fall for the body's full height all along it, by the box over its head and under its feet | not timed | forgives a second plane that leans like the one slid along, refuses a gap that fits and gives up half a fall | not kept |
| End a fall by the tick's cap alone, with no bound on pieces that get nowhere | a rule | a fall on a level edge of strewn ground took 8,528 sweeps, and 191 where the bound leaves 25 | not kept |
| Read every question that ran out of pieces as not borne | a rule | bodies on an edge at 5 degrees go without footing for up to 14 ticks | not kept: answered by the way it got |
| Give a piece up where its share of the fall comes to no unit, and leave a body that then neither stands nor sinks as it is | two rules | bodies hang between faces of 89.95 degrees and under a step of a roof | not kept: the least piece, and not one unit lower bears |
| Leave a replay's last step an allowance, 4,600 sweeps and the step that passes them | the answer "nothing is free" in the sweep | a bound that holds by the dearest step seen, not for any | not kept: 5,200 and no more |
| Step up with the feet, and read the levels before the body is asked for (section 3) | two sweeps of six, and nearly every reading of levels | none | step 4b, built |
| Read the levels at every lift, a slope's too | nothing | up to 18 voxels a part, to refuse two lifts in all the tables, which no wall was in the way of | not built |
| Count a hanging cube as one where its top is no higher than `step_height` (section 3) | frees Block A from its low side (1 of 3 approaches) | walks onto a block hung one voxel up: rough 16–27 % / 24–37 % (under 12° / 12–28°), calm 3–8 % / 17–33 % | not kept (owner, 2026-12-25) |
| Count a hanging cube as one like any other, or higher than two voxels too (section 3) | frees Block A from both sides (2 of 3; all 3 if higher too, not tried) | walks onto a block hung one voxel up: rough 99.9–100 % / 99.9–100 % (under 12° / 12–28°), calm 100 % / 100 %; opens shelves and sills | not kept (owner, 2026-12-25) |
| Break a tick off at 384 sweeps (above) | the gully's step from 772 sweeps (6,094 worst) to 388, replay of 12 from 5,200 thrown away to 4,656 (13 whole steps in a long replay) | a tick that reaches it is short of its way; 1 of 720 gully walks is held (B-PBPNAPI6NS5TVLIL) | step 4c, built |
| Drop a reversed round-1 axis past half the cap (192 sweeps) | none: held gully walk moved 0.041 m in 30 s (0.036 m with plain cap, 28.066 m without) | parted 1 of 19,200 patch walks under the cap (calm strewn, seed 11 walk 20) and 29 of 9,600 dug walks under the cap | not kept |
| Drop round-1 speed when a closed corner stops it (`grows[0]·wall[0] + grows[2]·wall[2] <= 0`) | raised held gully walk to 5.127 m in 30 s (still under half of 28.066 m); 0 of 19,200 patch walks parted | put 3 of 720 gully walks behind with the cap (up from 1) and parted 14 of 9,600 uncapped dug walks | not kept |
| Break it off at 256 or less | a third more | ordinary ground reaches it: 361 sweeps on strewn ground | not kept |
| Bound a long replay by its steps, 64 of them | nothing | the gully is past 3 ms after 14 | not kept: bounded by its work |
| In the look, ask only the cells the slide newly enters | slower than the whole box: three walks of the cells for one | | not kept |
| Try no shorter part where the very facet the leg met refused one | at most 3 of a replay's sweeps, no time | one more way to end a climb | not kept |
| Keep the last four places asked and not only the last | at most 4 of a replay's sweeps; the time within the noise in two runs | an array in the walker | not kept |
| Climb one or two parts at once, not four | nothing | none | not kept |
| One refused part ends the climb along a wall | at most 1 of a step's sweeps, 12 to 17 of a replay's | most walks up to 1 % shorter | not kept |
| Keep the last tick's answer while the place, the way asked and the ground are the same | nearly nothing: of the steps of 45 sweeps and more, 0, 0, 1 and 2 % are the tick before over again. A body pressed on a slope creeps, so its place is another each tick | the answer kept with the body, and dropped on an edit | not kept |
| A body at rest whose cells did not change is not stepped | nearly all of an idle body's step | a stamp of edits to compare | if a gate needs it: hunters move |
| Parts of 1/8 m instead of 1/16 | about a fifth of the prototype's sweeps, but nothing of a step's p99 as built (PLAN.md, 3b) | a coarser grain of the slope rule; the player stands for good 59 to 72 times where today's step gets on, and not 50 | not kept |
| Step far hunters every other tick | half | jerky mobs, and jumps on promotion | no |

## 9. The reduced tier

A mob there should ask the same sweeps of the same cells, and section 2's question for its promotion. Its ground then differs from the near mob's in where cells come from and in nothing else, and it cannot jump when a player comes near.

- *What it reads:* the eight nodes of a cell, and the marks saved for its chunk. Where nobody holds the chunk the nodes come from the generator, a pure function of seed and place, so a cell costs at most eight evaluations and no voxels.
- *The bound* becomes a count of cells and not of voxels, as reads are what the tier's budget counts. How many cells a tick 500 voxel reads are worth can only be said once the generator's integer nodes exist.
- *The memo* keeps cells instead of voxels: 64 cells cover what 4,096 voxels do now.
- *Longer pieces:* the tier will move a walking body several ticks' way at once. A piece may step up once, so it should be at most 1 m.

## 10. Who asks the step and its questions

Every facet call takes a reusable scratch `cells: &mut facets::Cells` (sized to `Limit`, zero allocations per tick) and either `reach: &facets::Reach` (built once per actor kind at load via `facets::walks_on_facets`) or `habitus: &MorkHabitus`, over a ground implementing `facets::Ground` (and `movement::Ladders` where ladders or ladder tops apply).

| Caller | Call today | Call on facets |
|---|---|---|
| `server/src/sim.rs`, player | `stepping_mode(habitus, &state, asked, &self.residency)`; `step(habitus, self.step_seconds, &ActorState { mode, ..state }, due.intent, &self.residency)` | `facets::stepping_mode(cells, habitus, &state, asked, ground)`; `facets::step_actor(cells, reach, &ActorState { mode, ..state }, due.intent, ground)` |
| `server/src/sim.rs`, `step_mob` | `overlaps_solid(habitus, &state.position, &self.residency)`; `jump_clears_step` then `step`; `walking(habitus, dt, &state, intent)` for `Stepped::tried`; `held_to_speeds(habitus, velocity)`; `StepBox::of(habitus, tick_hz, longest_run)` | `facets::overlaps_solid(cells, habitus, &state.position, ground)`; `facets::step_jumping_actor(cells, reach, &state, intent, ground)` when chasing (else `facets::step_actor`; `facets::jump_clears` if asked alone); `facets::tried(reach, &state, intent)`; `facets::held_to_speeds(habitus, velocity)`; `StepBox` from `Reach::most`, `Reach::ray` and climbing rungs |
| `server/src/sim/states.rs` | `overlaps_solid(habitus, &there, ground)` (judged against `Stepped::tried` from `movement::walking`) | `facets::overlaps_solid(cells, habitus, &there, ground)` (judged against `Stepped::tried` from `facets::tried`) |
| `server/src/sim/reduced.rs`, `reduced/walk.rs` | `step(habitus, dt, state, no_input, ground)` (falling); `overlaps_solid(habitus, &pos, &ground)`; `rests_on(habitus, &pos, &ground)`; local `bears` | `facets::step_actor(cells, reach, state, no_input, ground)`; `facets::overlaps_solid(cells, habitus, &pos, &ground)`; `facets::rests(cells, reach, &pos, &ground)`; `facets::bears(cells, reach, state, &ground)` (reduced walk sweeps cells via `Ground` in `slice/faceted-ground`) |
| `server/src/actors.rs`, rejoin and spawn | `overlaps_solid(habitus, &pos, &solids)`; `rests_on(habitus, &pos, &solids)`; `stand(habitus, x, z, &mut top, &mut solid_at)`; `reach_columns(habitus)` | `facets::overlaps_solid(cells, habitus, &pos, ground)`; `facets::rests(cells, reach, &pos, ground)` (or `facets::bears` if airborne/climbing); `facets::stand(cells, reach, x, z, y_voxels, ground)` (`y_voxels: Range<i32>` replaces `top`/`solid_at` closures: `seed_top..MAX_Y` for `Ground::Seed`, `MIN_Y..MAX_Y` for `Ground::Whole`); `facets::reach_columns(habitus)` |
| size / pose change (crouch → stand, promotion) | `!overlaps_solid(new_habitus, &pos, ground)` | `facets::fits(cells, new_habitus, &pos, ground)` |
| `server/src/nav/graph.rs`, `nav/class.rs` | `Collider::of(&class.habitus, chunk, solids)` (`walk`, `slide`, `fall`), `SKIN` | `facets::Cells` sweeps, `facets::overlaps_solid`, `facets::rests` and `facets::step_actor` with no `SKIN` (routes off for zombies; updated in `slice/faceted-ground`) |
| `server/src/residency.rs`, `residency/step_box.rs` | implements `Solids` and `Ladders`; `StepBox::of(habitus, tick_hz, longest_run)` | implements `facets::Ground` and `Ladders`; `StepBox` sized from `facets::Reach::most`, `Reach::ray` and climbing rungs |
| `core/src/world/slope/reach.rs` | `StepBox::of`, `body_reads`, `consumers`, `run_allowed` | reads `facets::Reach::of(habitus, tick_hz, limit)` (`most` and `ray`), including `terminal_speed / 2` slide sideways and level/bearing margins |
| `core/src/predict.rs`, `predict/view.rs` | `step(rules.habitus, rules.step_seconds, &cursor.state, intent, &world)` in loop; `holds_box(habitus, &state, terrain)`; `crowded` with `habitus.highest_speed()` | `facets::replay_actor(cells, reach, &base, inputs, &world)` (or `facets::step_actor` per tick while judging builds, counting toward `REPLAY_SWEEPS`); `facets::stepping_mode(cells, habitus, &state, asked, &world)`; `holds_box` from `facets::BodyBox` in whole units and `Reach::most`; `crowded` with `highest_speed().max(terminal_speed / 2.0)` |
| `core/src/build.rs` | `stands_in(habitus, feet, at)`, `stands_within(habitus, feet, at, margin)` | same names using `facets::BodyBox` in whole units, open-box convention (step 6); judge checks every voxel an act marks whole |
| `core/src/content/habitus.rs`, `validate_against_tick` | `habitus.validate_against_tick(tick_hz)` (called from `server/src/server.rs`) | `facets::walks_on_facets(kind, habitus, tick_hz, limit)` beside `validate_against_tick` (stores the returned `Reach` per kind; drops `off_the_seams` once skin is gone) |
| `core/src/movement/climb.rs` | `Collider`'s `slide`, `fall`, `rests_on`, `overlaps_solid`, `panel_along` | internal to `facets::climb`, called through `facets::step_actor`, `facets::replay_actor`, `facets::step_jumping_actor`, `facets::rests` and `facets::ladder_seen` |
| `capi/src/actors.rs`, `capi/src/remotes.rs` | `ladder_seen(habitus, &wire.state, terrain)`; `carry_fallen` via `Collider::slide`/`fall`; `teleported` using `highest_speed` and `step_height` | `facets::ladder_seen(habitus, &wire.state, terrain)`; `carry_fallen` via `facets::Cells` X/Z/Y sweeps (or neutral `facets::step_actor`); `teleported` uses `2 * VOXEL_METRES` (1.0 m) per tick for `step_height >= VOXEL_METRES` and `highest_speed().max(terminal_speed / 2.0)` |

What changes for them later:

- `StepBox`, `reach.rs` and `validate_against_tick` take the bounds of section 7. Today's sideways bound goes by the horizontal speed alone.
- `holds_box` must take the box in whole units, and a chunk that only the question of section 2 or the level reads has to be held too.
- `crowded` goes by `highest_speed`, which leaves falls out as the world's doing. On facets a fall goes sideways, by up to half its speed, so that has to be in it.
- `rests_on` in the reduced tier becomes section 2's question.
- A mob jumps only over what the step refuses, so `jump_clears_step` must ask the step and not the step height.
- D-BWD3ZZNLOFHRNKOO eases a rise of up to a step and takes a higher one for a teleport. That bound becomes two voxels.
- task/straight-walk (not on main yet) has `server/src/sim.rs` hand on `tried`, the velocity a step tried before any block was met, taken from `movement::walking`, and `server/src/sim/states.rs` judges by it along which axes the walk was stopped. The facet step holds a body on the ground to its walk speed and lets it bring no rise, so on facets `tried` has to come from the facet step's own rule (what `Aim::of` holds after `hold`), or the two disagree for a body faster than its walk.

## 11. Proof beside main

**Where it sits.** A new module, `core/src/movement/facets`, with its own trait for ground that answers with cells. Nothing in the server, the client or prediction calls it. `core/src/movement.rs` is not edited except for the line that declares the module. That main's step is untouched is shown by that diff and by main's own tests of it. The bench alone sits elsewhere, in `server/tests/world.rs`, as only that test binary is shipped to the reference machine.

**What it runs on.**

- Two patches of the trial's nodes, one of its rough field with the cave's mouth and one of its calm field with the overhang, each 64 by 64 voxels and as high as its surface needs, as `i16` files of 7.5 and 9.8 kB. A throwaway program writes them from the trial once, and none of its `f64` code comes along. For the bench it also writes the marks of acts strewn as thickly as the prototype's, 20,000 on 512 by 512 columns. Tests write their own marks out.
- Foam: nodes from an integer hash of a seed, for the random check.
- Small hand-made cells for the table: one plane, a ridge, a valley, a roof.

**Server and prediction.** Two grounds hold the same nodes and marks, one as a store of chunks and one as another store with an overlay. The same inputs run through both, with an edit arriving in the middle and the replay starting from an earlier state. The states must be equal bit for bit. A store that always answers would leave out what goes wrong in play, so the overlay's store can also hold a chunk back, and three more cases run:

- an act whose marks lie in two chunks;
- the same act while one of the two chunks is not there: the replay is broken off, the state and the pending judgements are what they were before it, and once the chunk arrives the retry equals the server;
- for each mark of an act, an input path that goes otherwise if that one mark is missing.

This proves the shared step, over edits. It is not evidence that the client's prediction works, which slice/faceted-ground has to bring.

**Another host** is CI's Windows job. It runs a short list of tests by name, so the hash test's name goes into both of its lists, the filter and the check of the log that fails when a named test did not run.

## 12. Tests

Each is first run with its fault put in, and must fail. A fault that leaves its test green sends the test back, not the fault. Those marked † were tried in the prototype with the fault named, and failed as they should.

*The slot of the tests for 4a,* in voxels: `h = s (|x − z| − 1.25) − c (x + z)`, depths divided by 64 for the steep ones so that they fit the type. `c` = 1 gives a line at 54.7°, 13/16 one at 49°. The body is 5/16 m to each side and is let go at rest with its middle at x = z = −0.9375 m, its feet on the line. The roof is cubes, three deep, over each column from `4 − 2c · max(x, z)` up, rounded up. The body that just fits is `(4 − 1.25 c) / 2` m tall, and what is over the head is taken off that. The slot of 89.96° has `s` = 1,000 and no roof.

| Step | Test | Fault it must catch |
|---|---|---|
| 1 | greatest depth against a brute search, random | one tetrahedron's axes swapped |
| 1 | the box is clear after every sweep, random sweeps on both patches and in foam, all habitus | a contact one unit too far |
| 1 | † a sweep at 64 m/s at a wall one voxel thick: the body is on the near side | a sweep along the level that looks only at its end |
| 1 | a sweep down past one hanging voxel, long enough that the body would end wholly under it, which is asserted to be clear: the body is on top | the same for a sweep down, that fault alone |
| 1 | the same dug room in solid, steep, upright and overhanging field, and across a chunk's border | a cut judged by the gradient behind it |
| 1 | middles and box faces at a depth of exactly zero, on both sides of a chunk's border | zero filled for marks, open for bodies |
| 2 | † a diagonal walk down 40° is grounded in every tick; the same with the second leg stopped by a block | put down once a tick |
| 2 | † a passage at 45° with 0.02 m to spare is walked up and down without a jump, at nine tenths of open ground's pace | a climb that gives up at the roof |
| 2 | 51° never bears and 49° always does, at 10, 30, 60, 120 and 1000 Hz | bearing told by how far a tick sinks |
| 2 | a closed wedge; gullies running down at 5°, 49° and 51°; a steep facet against a cube's wall, level and at 51°; sides of 60° and 75°; promotion and a jump in each, at the same rates | a fixed quarter for the limit's sine squared; the fall turned along one facet at a time; promotion that asks only the first half |
| 2 | the 5° and 49° gullies are walked up and the 51° one is not | a climb begun only at a facet within the limit |
| 2 | a stand on two facets, a ridge narrower than the box, facet and cube | bearing judged under the middle of the feet |
| 2 | 49° is walked up and 51° is not, on eight headings | the limit taken for each axis alone |
| 2 | section 4's open cases, at 0.17 m and 1 m a leg: the climbed rise over the way, over the whole walk and over its worst stretch | only the part's end asked |
| 2 | on calm ground with every facet within reach inside the limit, every walk goes on; for a stopped one, in every slow tick but one that lands, a facet past the limit is among those it touches where it stands or within the climb's shortest length on the sides the walk asks for, those in the way that ended a leg, those that refused the last try of a climb and those that cut a crawl short; not one only another try, a fall or the question of bearing met. Places off long runs are walked by hand too | a climb held to the slope of the facet it met |
| 2 | a walk at a slant from a slope into a steep side goes along the side, whether the crawl before it is given up or kept | the wall taken from the face first met |
| 2 | a body pressed at 45° on a steep facet turned from the axes moves along it | no turn along the level line; the wrong axis first |
| 2 | a fall onto steep ground slides to the foot and then stands | a steep facet that bears |
| 2 | facets of 45° and 55° in turn, walked from below and slid over from above | an average over the leg |
| 2 | off a cliff: grounded until the last corner leaves; a leg of 1 m off a cube ends in the air | following the ground without a bound |
| 2 | a gap one unit wider and one narrower than the box | a skin left in |
| 3 | a grounded state with a speed upward under a roof; a kind that hardly falls, promoted; a low opening under a high apex; a leg out of its parts (step 3b has a longer leg for it) | the rise kept; the look sized as a tick; the jump asked from the apex alone; way left taken for stopped |
| 2 | the full diagonal and one axis at the least speed the step offers, at the fastest tick, walking. `walks_on_facets` holds a kind's content to it; loading does not call it yet | a least speed of one unit a tick and not √2 |
| 3 | nothing is read outside the declared box, over every mode, a speed brought along, the jump's question, and a fall at 64 m/s onto 51° at a chunk's edge; the ground counts | sideways by walking speed alone; a flag read that is not counted |
| 3b | section 5's fall that hangs and walk that stops early, each in its eight forms turned and mirrored | the head raised with the feet, in the turn of a fall and in a climb, one at a time |
| 3b | over random runs under low roofs and hanging blocks no tick ends in the ground, and every body left alone comes to stand | the head's room not asked for a part that is kept |
| 4a | a gully with two cubes under a roof too low to pass them: the body falls to them and stays on its side; without the cubes it falls on (written, ignored until then). Without the roof it stays as well: the gap between the cubes is 0.5 m and the body 0.625 m wide, so the ignored test's other answer was wrong, and a body of 1.5 m does not fit there either | a turn's room asked only where it lands |
| 3b | a walk into a slope at limits 0, 1 and 2 | a way not bounded before it is narrowed |
| 3b | a body 0 to 3 units over flat ground at the limits about where a fall sinks as far | a look that calls borne what the fall does not |
| 3b | a walk under a level roof on ground rising along both axes goes on along the floor's level line | a roof turned along that does not come down |
| 3b | a climb refused at once leaves the body resting as it was | what was known of the support dropped |
| 3b | one stop a leg is told, the one it is turned along | the refused climb's face told beside it |
| 3b | a walk under a roof that comes down with the floor goes as far as there is room | a part that lacks room not tried again shorter |
| 3b | a walk gets out from under a roof in a corner of the rough patch, where less than a crawl's room is left | the crawl left there not taken |
| 3b | a body 0.5 to 15 mm to the side of a ridge with sides at slope 2, along an axis on four sides and along the diagonal on both, is not borne, nor promoted | ground counted for being near |
| 3b | the look answers nothing for a body in a gully down 5° between sides of 60°, which is borne, and answers for one side alone | a second face in the way not heeded |
| 3b | a walk crosses a strip rising at 1.4 and 40 mm wide, from ground at 0.5 onto ground at 0.025, from 10 to 770 mm before it, at 3 and 5 m/s with an acceleration that starts it anew each tick, along both axes | a refused part not halved |
| 3b | a walk crosses a strip of 56° and 44 mm that can only be landed on just inside, from 8.5 to 33 mm before it | no way swept at a part's own lift |
| 3b | a passage whose roof comes down by 5 mm before its floor drops is not passed, along both axes | the head lowered |
| 3b | a climb whose trailing edge is past a low lintel by the part's end does not go under it, on four sides | the head asked only where the part ends |
| 3b | a diagonal walk goes up a gully `h = 2\|x\| + 0.5z` from its middle, along both axes and to either hand, at 3 and 5 m/s | a refused facet not climbed again |
| 3b | bodies of 0.4 m slide in a fall as one of 1.8 m does, over six grounds. With 4a one of 0.11 m takes shorter pieces: over the four grounds where no corner parts the two it stays within 64 units. The trial had 34 at the most, the fault has 234,647 at the least at 10 Hz | a turn lifted by the feet alone; with 4a, a fall ended after eight pieces whatever they got |
| 3b | a leg of 0.3 m up the narrow gully runs out of its 64 parts, has way left, has met nothing and asks no jump | the parts counted by ways along; way left taken for stopped |
| 3b | step 2's tests of bearing, unchanged; and slopes of 48° and 51° asked from 0 to 3 units over them, across a chunk's and a cell's border too | the look down two units long, which does not tell of what is two units off |
| 3b | at every question of every run with assertions the look and the turned fall agree | a second face in the way not heeded |
| 3b | the sweeps of a step over the bench's samples on the rough patch, at p99 and on average, each cap about halfway to what one saving taken out gives | the look taken out; the raised feet serving one part each |
| 4a | a ledge of cubes hung from that roof, over the crease the fall goes down: bodies of 1.35 m (25 mm to spare) and 1.37 m (5 mm) pass, one of 1.40 m (25 mm too tall) does not | a gap refused by the lifted head, with no question in doubt |
| 4a | the same crease with a second face that leans alike and stands higher, with room under it and without | a face forgiven for how it leans |
| 4a | falls of 1 m at once and in eight parts, with breaks on the cell border (`x = 4` voxels): within 4 mm on planes (worst 0.0 mm) and off a slope's end (−2.5 onto −3.5, leaving the first slope through air onto the second; worst 2.0 mm); within `ceil(PART / 8 · √2)` = 12 mm on the sharp crease `h = 10 + 2|x − 4| − 2z` starting on its walls (both sides met; worst 6.9 mm). On one wall of that crease a `PART`-grain piece moves `PART / 4` (15.6 mm) across and along before dropping, so a body starting at least `PART / 8` (7.8 mm) from the middle clears the far wall on `x` and lands up to `PART / 8` past the middle and `PART / 8` further along the crease (`7.8 · √2 = 11.05` mm, rounded up to 12 mm) | the rest of a fall dropped where it leaves its faces: plane 122 mm, crease 116 mm, end 118 mm (each fails on its own) |
| 4a | the same on the rough patch, 3,200 random falls: at least 2,400 come within 1 cm. The trial had 2,930, the fault has 1,807 | the same |
| 4a | a fall of 3 m off a slope's end on the cell border (`x = 4` voxels) through air onto a second slope with a block at `x ∈ [2.5, 3]`, `z ∈ [1, 1.5]` m: leaves the first slope, lands on the second, meets the block, passes past `x = 3` m, and drops over 2.07 m (`3 · 9/13 = 2.077` m by geometry along the block's face on the second slope; least 2.123 m) | the same: does not leave the first slope |
| 4a | a body left alone under low roofs, on the salts of seeds 71 and 73 and in a made low-roof steep slot ending on a flat floor 1.5 m below: every fall tick is borne or ends lower, and each body stands within 60 ticks | the same: the made low-roof slot stays ungrounded above the floor after 60 ticks |
| 4a | the slot below at 54.7°, `s` = 80, 200, 600, 900 and 1,000, no roof, 30 Hz, 40 ticks: grounded in none, and from the 11th on down by over 9,000 units in each. The trial had 9,782 at the least. At 49°: grounded in all | work that ran out read as footing: at `s` = 1,000 grounded in 38 of 40 |
| 4a | *the least piece:* the same at `s` = 900 and 1,000 under the slot's roof, 66 units and 1 mm over the head: grounded in none, and from the 11th on down by at least 75 units in each. The trial had 151 | a piece given up where its share comes to no unit: grounded in 14 to 16 of 40, and down by 0 |
| 4a | *the feet first:* the same at `s` = 2, 80 and 600, 0 and 66 units over the head: grounded in none, and from the 11th on down by at least 75 units in each (least 152) | the whole body lifted at the fine grain: grounded in 25 to 34 of 40, and down by 0 |
| 4a | *not one unit lower bears:* let go at `s` = 2,000 with the foremost edge 1, 40 and 200 units past a step of that roof, which touches the head: grounded in all 40 | the second rule left out: grounded in none and lower in none |
| 4a | *the question's own way:* on the dug ground of random nodes of seed 1, from [1, 1, 1] + [1.3994637, 0.48722267, 6.0146313] at [2.1805797, −0.8000001, 4.4994526] m/s, forward, yaw 4707: one tick ends borne, 10,520 units lower | the tick does not go back to where its fall began: no footing and 0 lower |
| 4a | three places on edges of the strewn patch where the question runs out of pieces and the way it got is gentle: grounded | work that ran out never read as footing: grounded in none |
| 4a | *exhausted work is no footing:* a plane leaning 1 in 360 at a 0° limit: neither borne by `rests_on` nor by the tick fallback, and the tick ends lower | exhausted zero-sink question with nothing known under the body not sweeping one unit down: grounded and 0 lower |
| 4a | bodies of 0.1 m and up on diagonal creases under a roof that comes down, across a chunk's border: no box asked of is turned inside out, and the feet go up by at most 1,024 units more than the head | the lift and the drop bounded apart: 5 boxes of 3,744 runs inside out; the lift not held after rounding: 1,139 units |
| 4a | the question asked by a body pressed on the rough patch, at a named place: at most 32 sweeps. The trial had 23, the fault has 41 | the question not ended once it has sunk too far |
| 4a | the question asked in the slot of 89.96°: at most 120 sweeps a tick. The trial had 39, the fault has 379 | the question not ended after its eight pieces |
| 4a | a fall onto a level edge of the strewn patch, at a named place, with no cap: at most 70 sweeps. The trial had 25, the fault has 191 | the fall not ended by pieces that get nowhere |
| 4a | the fall in the slot of 89.96°: at most 900 sweeps a tick. The trial had 426, the fault has 2,157 | the fall not ended by the cap |
| 4b | one block, two blocks, in twelve heights over the ground, four sides, both patches, player and all mobs; success is standing on that cube. The blocks A and B of section 3 are written out as held | a step by height |
| 4b | no step goes from the ground or below onto a second block, over every run of the tables, by levels that the test works out from the marks and the field. A slope's lift that ends on one is told apart, and rises no more than 1/16 m | the levels taken from the voxel the sweep met |
| 4b | a sill one up and two up, and one under too low a roof; stairs of blocks with treads of one and two voxels; one block beside two; a rim that is part ground and part block, met on either side; out of a pit of one and of two | the lowest of the floor ahead taken, or the highest of the floor under the body |
| 4b | out of a hole one deep onto a rim that is a gentle crease of two steep faces, its line up by 0, 0.1 and 0.5: stepped, and stands | what bears the body read off the one face |
| 4b | untouched ground asks no level and makes no sweep for a step up | the mark of the cells near not asked |
| 4b | a validated 1 m body with a 0.5 m step gets onto one block at 0.725 and 0.90 m, and not onto two | the step's feet raise held to three quarters of the body's height |
| 4c | a tick that reaches the cap keeps its speed and its parts, ends clear and borne or falling as any other, starts no loose second leg, exercises the 30 Hz grounded-to-loose fallback, and takes at most 733 sweeps at 30 Hz on unedited ground (349 past 384; 458 falling; 801 universal; jump allowances apart) | the way that is left taken for stopped; loose second leg bypassing the cap |
| 4c | up the gully to a wall across it, with an opening beside the wall: out by it, with the cap | the count kept from one tick to the next |
| 4c | walks on the patches, untouched and strewn, once with the cap and once without: place, speed, footing and the jump's answer are the same in every tick, and no tick reaches 384 (built step had 362 on strewn ground, 360 on the pinned calm-strewn walk) | a cap of 256; a look not counted |
| 4c | the walk that the cap holds in the gully (PLAN.md), 30 s: at least half as far as without the cap (`#[ignore]` on plain 384 cap: 0.036 m vs 28.066 m; left to B-PBPNAPI6NS5TVLIL) | the cap as in the trial: it creeps by 5 units a tick |
| 4c | the sweeps of a tick by the step's own counter are those the test's watch counts, over every walk | a look not counted |
| 4b | a replay in the gully and on dug ground, stepped on until it is thrown away: 5,200 sweeps and not one more, by the test's own count | the sum begun anew at each step; asked only after a step |
| 4b | ground 0.65 m over a layer: holes one and two deep, one filled again by half, a floor partly blocks | dug marks counted without asking the field |
| 4b | a slab one voxel up; a block on the side of steep ground | cubes counted instead of voxels |
| 4b | a kind with a low `step_height` at one cube | the count given to every kind |
| 4b | rows of one and of two, pressed on at 45° | put down once a tick |
| 4b | a leg of 1 m at one cube and at two | a lift by the whole leg |
| 4b | a rim of 0.65 m under a roof at 2.5 m, for 1.8 m and 1.9 m of body; a dug tunnel 2 m high, level and stepped; under the overhang | a lift to fixed heights |
| 5 | a climb over a natural-facet-to-cube seam, through a two-voxel shaft with a hatch, and every way of taking hold and letting go | ladder pull snagging on a gentle facet slope; ladder run tops ignored (`RunTops::ACTIVE = false`) |
| 5 | a flier pressed against a steep facet and under a sloping roof, never overlapping, falling on loss; noclip reading zero cells and clamping `MIN_Y..MAX_Y` | Y sweep skipped under roof; world-height clamp omitted |
| 5 | random bodies told clear and borne across patches, gullies, wedges and ladder tops stay in the next step; `stand` across slopes, overhangs, exact-fit cavities, gullies and unheld chunks; `fits`, `stepping_mode`, `bears`, `held_to_speeds`, `tried`, `reach_columns`, `ladder_seen` | `rests` ignoring bearing; `stand` skipping `rests_on`; `stepping_mode` releasing buried `FlyThrough` |
| 5 | nothing is read outside the box through mode changes, on ladders and by the ladder's ray | the ray left out of the reach |
| 5 | the least speeds, for climbing and flight | as in step 2 |
| 6 | a block's ground made whole under somebody's feet; a body inside the ground can leave | the judge asks of the block alone |
| 6 | the replay equals the server's step, with section 11's cases | half of an act's marks laid over; a broken-off replay that keeps its state |
| 6 | the walk's hash, on Linux and Windows | a rounding order that differs |

Contact with a target, in every test that counts approaches, is what the step's own sweep reported during the tick.

Random checks run with a fixed seed in the suite, and longer by hand with others.
