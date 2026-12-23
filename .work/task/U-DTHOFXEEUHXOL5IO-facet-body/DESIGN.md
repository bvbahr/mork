# A body's box on facets

How an actor's box walks, lands, stands, jumps and steps up on faceted ground (D-BBQJOQ6UQIO44Q34).

"Checked" below means run in a throwaway prototype on gpc21, on the trial's own field with its nodes rounded to whole numbers and on small grounds made by hand. "Inferred" means nobody has run it. All of it is in `/scratch/agent1/mork/facet-body/`, each name starting `U-DTHOFXEEUHXOL5IO-design-`: `proto` (source), `disproofs.md` (what would disprove each check, written before its run), and the outputs `fixtures`, `faults`, `blocks`, `rows`, `roam` and `cost`, with the last ticks of every failure in the `…-traces.txt` files.

The prototype has one flat array and no chunks, so nothing here is checked across a chunk's border.

## The design in short

- The box stays an upright box and still moves one axis at a time. On facets, each move is an exact sweep in whole numbers.
- A facet of 50 degrees or less is a floor. A steeper one is never a floor: it is a wall to a body that walks and a slide to one that falls.
- A walking body goes up and down in short parts, so the limit holds along its way and not only where it ends.
- A step up is given by counting voxels built above or dug below the natural ground, not by height.
- One question, whether something bears the body, is asked for standing, for jumping and for a mob's promotion.

## Cost limits

Written and committed (42f7f013) before any of the new step was run, so that no figure of it could shape them. They are engineering limits, not records of what players notice.

**256 hunters: the step may add at most 1.3 ms to the tick's CPU p99, over today's step of the same bodies.** The tick's budget is 8 ms p99 on the reference machine. The newest recorded P256 with its burst stands at 5.31 ms there on the performance governor (run 20261223T195613Z-scenario-world), today's step included. That leaves 2.69 ms, and half of it is the most the ground may take: bashing, corpses and the wire of the new ground want the rest. It comes to 5 µs a hunter over today's.

**One player: a step takes at most 15 µs at p99.** The bound comes from prediction, which steps again every input the server has not answered. A connection of 250 ms has some 12 of them at 30 Hz, and all of them together may take 2 % of a frame at 120 Hz.

**The second limit's arithmetic was wrong.** 2 % of that frame is 167 µs, and 12 steps of 15 µs are 180. Nor does a p99 for one step bound the p99 of twelve in a row. So the reason given for the limit binds, not the 15 µs: **a whole replay of 12 steps takes at most 167 µs at p99**, which is 13.9 µs a step. The 15 µs stays on record as the looser of the two. The 12 is itself a choice: at 250 ms the client asks for a lead of eight ticks, and frames that come late add to it. Replays of 8 and of the most the content allows are reported beside it and judged by nobody.

**How they are compared.** A pass is the turn of all 256 hunters, with the jump each asks for. Passes of today's step and of the new one alternate over the same bodies. The first figure is the new passes' p99 less today's, over at least 10,000 of each. The p99 of the paired differences is reported beside it, and the larger of the two is held to the limit.

**What disproves them.** Either figure over its limit on the reference machine. At twice a limit (2.6 ms, 334 µs) the task stops and goes back to the design: at 2.6 ms the horde has no headroom left at all.

No recorded figure isolates today's stepping of 256 hunters on the performance governor. The gate run therefore measures both side by side.

## 1. What a box meets

| Voxel | Solid |
|---|---|
| marked whole | its cube |
| marked empty | nothing |
| unmarked | the part of its cube where the field's depth is above zero |

The field is linear in each of a cell's six tetrahedra, so an unmarked voxel's solid is at most six convex pieces, each cut by one plane. At a seam each voxel follows its own row of the table: a natural voxel beside a dug one ends in a cut face. A cell lies within one chunk and both chunks compute the border's nodes from the same seed, so a chunk border should be no seam at all (inferred).

**A body overlaps the ground** when its open box and a piece share volume, so a box that only touches is clear. For one tetrahedron the question is the greatest depth on the box clipped to the voxel (or to the whole cell where nothing in it is marked) and to the tetrahedron. The tetrahedron only orders the three coordinates, so the greatest depth lies at a point whose coordinates are all bounds of the clipped box. It is found in a few integer operations with no rounding. *Checked:* two million random cases agree with a brute search.

**A sweep** along an axis asks the same question of the volume the box newly enters. That volume only grows with distance, so the first contact is exact.

**A sweep tells what face it met, not what field lies behind it.** Contact is with one of three:

- a cube's side;
- a *cut*: the side of a voxel or cell, with natural ground right behind it;
- a *facet*: the field's own plane, with its gradient.

A cube and a cut bear a body whatever the field does behind them. Only a facet is asked how steep it is. If several are met at one distance, one that bears is told of first. *Checked:* the floor of the same dug room bears at the same height in solid ground and in cells whose field there is at 70 degrees, upright, and facing down.

Why nothing passes through or sinks in, at any speed: a move ends at the largest whole distance whose entered volume is clear. If the box was clear before the move it is clear after it, and every move of the step is such a sweep. Speed only makes the volume longer. *Checked:* no overlap in 8.2 million ticks on the trial's rough and calm fields, untouched and with 20,000 edits each, nor in 2.4 million in a foam of random nodes full of roofs and pinches, at 30 and 120 Hz. Both include throws of up to 64 m/s an axis. That a body is clear does not show which side of a thing it is on, so two more were run: a fall of 2.1 m in a tick stops on a single hanging voxel, and 64 m/s stops at a wall one voxel thick.

Not sticking has no such proof. It is argued in sections 2 and 4 and rests on tests.

A body that starts inside the ground (an edit raced it) is held only by what it would newly enter, so it can leave and cannot go deeper.

*Alternatives.* Sampling points of the box is cheaper but passes thin slivers and edges, and no density of samples is a proof. Sweeping along the slanted path, or a general convex solver, needs divisions and tolerances, and tolerances are what makes a body stick or sink. A capsule or a single foot point changes what fits through a gap and says nothing of the box, which is what this task has to show.

## 2. Standing

**One question: is the body borne?** It is, if

1. a downward sweep of one unit meets something that bears: a cube, a cut, a facet within the limit, a ladder's top; or
2. it meets only something steep, and the body, let down from there by 1/64 m and turned along whatever steep facets it meets, sinks less than a quarter of that. It is wedged.

The answer depends on the place and the ground alone, not on speed or on the length of a tick. The step sets `grounded` by it, a jump needs it, and a mob's promotion asks it and nothing else, so the three cannot disagree. (L-6FAJBNIF3TNMU2FA is what happens when they can.)

The quarter follows from geometry. A free slide on one facet sinks by the sine squared of its angle, and past 50 degrees that is over 0.58. *Checked at 10, 30, 60, 120 and 1000 Hz:*

- On 51 degrees a body is never borne and never jumps, and sinks as far as a frictionless slide does.
- On 49 degrees it is borne in every tick and does not move.
- In a wedge of two 60 degree facets it comes to stand, promotion says the same in every tick, and a jump rises.

A slide that is stopped sideways takes only half of the room there. Taking all of it sent the body from one wall of the wedge to the other at one height for ever, which showed only at 10 Hz.

**A walking body follows the ground down,** by at most 1/16 m at a time, after each part of each leg. It has to be after each leg: put down only once a tick, it was off the ground in 51 of 60 ticks of a diagonal walk down 40 degrees. Where nothing is found within 1/16 m it falls. So a body walks down off an edge lower than that, and falls off a voxel, however long the leg.

## 3. The step up

**The rule.** Every floor has a level: how many voxels it was built above the natural ground of its column, or dug below it. Only voxels *whose middle the field fills* count as natural ground, so slivers never count. The level is asked of the voxels under the feet.

| Floor | Level |
|---|---|
| a facet, a natural voxel made whole, a dug one filled again up to the top | 0 |
| any floor in a voxel the field fills | minus the dug voxels right above it that the field fills |
| a whole voxel the field does not fill | 1 if the field fills the voxel below, else 2 |

2 stands for two or more either way. So a slab that hangs one voxel up is at 2, and a hole two deep whose lower voxel is put back is at −1. Where the voxels under the feet differ, a body stands on the lowest and steps to the highest.

A walking body that is blocked, and that the slope rule does not carry on, steps up once a tick, onto something that bears it, if one of these holds:

1. **By the count:** the level rises by exactly one from a floor at −1, 0 or 1, and the rise is under two voxels. This needs a content `step_height` of a voxel or more. A kind whose content sets less is one that is not to climb a cube, and stays so.
2. **By the height:** the rise is at most `step_height`, and the floor it stands on, the floor it goes to or what blocks it is a cube or a cut. Not from the ground or below it onto a floor at 2: two are a wall.

From natural ground onto natural ground over a natural facet there is no step, only a slope.

**What lies ahead is felt for, not guessed.** The body is swept up as far as the roof lets it, at most just under two voxels. Its soles alone, one unit high, go on from there by up to 1/16 m and down onto what is there. Then the whole body is tried at exactly that height. The soles alone, because a roof ahead that leaves room for the body on the rim would stop the body at its highest. *Checked:* a rim of 0.65 m under a roof at 2.5 m is walked onto by a body of 1.8 m and refused to one of 1.9 m.

*Checked by hand-made grounds:* on level ground 0.65 m over a layer, a hole one deep lets a body out, one two deep does not, one with its lower layer put back does, and so does one whose cut floor is partly blocks. A slab one voxel up is refused. One cube is walked onto with a `step_height` of 0.6 and refused with 0.3.

**On the fields**, walking straight, no jump. Success is standing on the very cube, or standing clear of the hole. Each cell is the range over the player and the three mobs with their own boxes and speeds.

| | under 12° | 12–28° | over 28° |
|---|---|---|---|
| one block stood on, rough | 100 % | 99.9 % | 97.7–97.8 % |
| one block stood on, calm | 100 % | 100 % | 98.8–98.9 % |
| two blocks stood on, both | 0 | 0 | 0 (of 77,665 approaches in all) |
| row of ones, slid along, rough | 100 % | 100 % | 99.4–100 % |
| row of ones, slid along, calm | 100 % | 100 % | 100 % |
| row of twos, rough | 0.3–0.7 % | 1.2–5.6 % | 6.5–8.0 % |
| row of twos, calm | 0–0.3 % | 0–2.2 % | 3.1–5.7 % |
| hole one deep left, rough | 99.2–99.7 % | 98.1–98.9 % | 77.8–83.6 % |
| hole one deep left, calm | 99.8–100 % | 99.8–99.9 % | 87.9–90.3 % |
| hole two deep left, rough | 5.5–7.2 % | 9.2–12.7 % | 21.6–25.1 % |
| hole two deep left, calm | 0.3–0.7 % | 6.0–9.2 % | 22.4–26.8 % |

The degrees are the land's lean without its noise. Not in the table: fixtures that could not be made (at most 21 of 4,000), starts where nothing bore the body or the ground was already as high as the top (up to 6,906 of some 16,000), and walks that never met the block. The outputs count each.

The first round's table is withdrawn. It took any body at the right height for one on the block, had no traces, and ran the player only.

**Where it does not hold,** now from the traces:

- *Single blocks under 28 degrees:* three approaches of 5,400 to 6,200 for each kind, all on the rough field, and none for a steep facet. In two the block was put against the side of steep ground, so its own column is two or more below it: by the count it is at 2, though it rises only 0.4 m. In the third the body stands two voxels below the block's top.
- *Rows of twos:* no step was ever given from the ground onto a second block. In every case the body was already level with a top, because the row crosses a slope and the ground beside its lowest columns reaches them. A wall is as high as the ground beside it lets it be.
- *Holes two deep:* nearly all by the height, over a rim within `step_height`; the rest without a step, over a side that slopes down to the floor.
- *Holes one deep that hold a body:* almost all have a rim or a side past the limit. A jump gets out.

*Alternatives.* No single step height does it: in the first round 0.6 m failed 27 to 31 % of single blocks, and 0.75 m still failed 3 to 7 % and let 3 to 7 % of twos through (not rerun). Counting in blocks as if the ground were cubes: natural ground itself climbs a voxel every other step at 27 degrees, so a block on a slope counts as two. Levelling the ground round a placed block: it changes what the owner said yes to.

This changes D-4DJW22T654YXHX4K, which goes by the rise.

## 4. Steep ground

**The rule: a facet steeper than the limit never bears a body, and no part of a walk rises faster than the limit.**

- *Going up:* a climb begins only at a facet that bears. It is done in parts that rise at most 1/16 m, and each is kept only if it ends on something that bears and has risen by no more than tan 50° times the way it went. Otherwise the facet is a wall.
- *Along a wall:* what is left of the walk is turned along the facet's level line, and the axis that leads away from the facet goes first, so the body slides along instead of stopping dead.
- *Going down:* the body is no longer borne. It falls, and the facet turns the fall into a slide, until something bears it.
- *Jumping:* a sliding body cannot jump. A jump from good ground may cross a steep piece, and lands on it as a fall does.
- *Falling onto it:* the part of the fall that goes into the facet is lost and the rest goes on along it.
- *Alternating facets:* each is judged alone. An average over a distance would depend on speed and heading, and would let a player zigzag up any slope.

**Why the way is measured as well as the facet.** The highest ground under a box is a maximum of heights. Where every facet bears, each changes by at most tan 50° a metre, so their maximum does too. A body that would have to rise faster is being carried by something that does not bear, such as the lip of a facet that touches its side. Without the measure such lips were climbed in the foam at up to eight times the way along. With a looser measure bodies stuck on calm ground. *Checked:* none of 7.4 million lifts broke it on the fields and in the foam.

**What this does not see:** a steep bit lower than 1/16 m that begins and ends within one part. That is the grain of the rule. Coarser parts of 1/8 m saved only about a fifth of the sweeps.

*Checked:* a strip of 55 degrees between level pieces is not climbed. A leg of 0.9 m in one tick gets onto one cube and not onto two, and off a cube half a metre high it ends in the air and not on the ground. A passage at 45 degrees with 0.1 m and with 0.02 m to spare is walked up and down as fast as open ground.

The comparison needs neither angle nor root. The depth's gradient is three differences of nodes, and a facet is within the limit when it faces up and `(gx² + gz²) · 65536 ≤ T · gy²`, where `T` is the tangent squared times 65536, rounded: 93,080 for 50 degrees, right to about a ten-thousandth of a degree. Content states degrees. The server turns them into `T` once and sends `T`, so no client computes a tangent.

**How often a walk is held up.** Straight walks of 4 s without a jump, slower than a tenth of the walk for 0.7 s on end:

| steepest land on the way | rough, player | rough, mobs | calm, player | calm, mobs |
|---|---|---|---|---|
| 12–24° | 3.9 % | 0.4–1.5 % | 0 % | 0 % |
| 24–36° | 5.8 % | 1.2–3.7 % | 0 % | 0 % |
| 36–48° | 16.3 % | 5.1–10.7 % | 2.5 % | 0.6–1.3 % |
| 48–60° | 21.2 % | 7.0–12.9 % | 15.1 % | 5.9–10.2 % |

Mobs walk more slowly and so meet less. On calm ground every one of these was stopped by a facet past the limit. On rough ground all but 14 of 804 were, and the rest by a rise the climb refused with no step to take its place.

So the terrain's steep facets and this rule hold a body up together, and the figures cannot part the two: another limit, or another way of going along a steep facet, would give others. They do not show that the field is too rough. What they do show is that no body was held up on ground that is all within the limit.

A walking body keeps its level speed uphill, as it does on steps today, so at 50 degrees it moves 1.56 times as fast along the ground. Whether that feels right is judged when it can be played (PLAN.md, "After this task").

## 5. Tunnels, roofs, edges and gaps

A roof is a facet that faces down, met by the same sweeps: it stops a jump, limits a lift, and is a wall to the head.

- A climb that meets a roof goes on by as much as the lift it got allows, and then takes its next part. *Checked* by the narrow passage of section 4: giving up at the roof instead holds the body fast in it.
- A step needs room for the body raised by the step on *both* sides of the riser. In a stepped tunnel 2 m high a body of 1.8 m does not get up a voxel. Cubes do the same today.
- The lattice is 2 m wide, so a natural passage lower than a body is a pinch in a larger one, not a long crawl. Low tunnels are dug, and those have cut faces.

Cliff edges need nothing special: a corner on the edge bears the body, as today. A gap is passed exactly when the box fits. There is no skin any more, so a player 0.6 m wide enters a gap of 0.6 m and not one of 0.5 m.

*Checked:* on untouched ground none of 12,000 roaming bodies ended where it could not leave. On ground strewn with pits 1.5 m deep, 14 players and 1,113 mobs did. Each of them stood where no side was open and none was lower than its jump.

*Not checked:* a stepped tunnel, the trial's own cave and overhang.

## 6. Numbers

| Quantity | Type | Why |
|---|---|---|
| node depth | `i16`, 1/256 voxel | what the field is rounded to already; ±128 voxels, clamped |
| lengths and places in the step | `i32`, 2⁻²⁰ m (0.001 mm), from the body's own chunk | a cell is 2²¹ of them |
| depth on a box | `i64`, 1/256 voxel times 2²¹ | products of the two above, exact |
| slope | `i64` | exact, section 4 |
| velocity | `f32`, as today | acceleration and wishes are today's arithmetic |
| the state's position | chunk and `f32` offset, as today, always a multiple of 2⁻²⁰ m | a chunk is 2²³ of them, so an `f32` holds each exactly |

A tick turns velocity into a whole distance once per axis, by cutting off the fraction. From there to the new position nothing rounds, so the order of arithmetic cannot matter. The wire already sends the body exactly, so it stays as it is.

**Slow movement and fast ticks.** The first grid of 2⁻¹⁴ m lost whole movements: content may fall at 0.001 m/s and tick at 1,000 Hz. Each tick now loses less than one unit an axis, which is under 0.03 mm/s at 30 Hz and under 1 mm/s at 1,000 Hz. *Checked* at 0.05 and 1 m/s at both rates. Content is refused at load if a walk, a climb, a flight or a fall's first tick would move less than one unit. Today's check asks half of that, and only of a fall. Carrying the remainder instead would add three numbers to the state, the wire and the save, for speeds nobody can see.

**One convention, for marks, collision and `stands_in` alike:**

- *Zero:* a depth of zero is open. A voxel is filled when the depth at its middle is above zero.
- *Depths:* a node's depth is rounded down to 1/256 voxel once, where it is made. Marks, slivers, owners and collision all read that number and never the field's own.
- *A box:* a kind's radius and height are rounded to the nearest unit once, at load. The step, the reach, `stands_in` and prediction all take the box from there.
- *Touching* is not overlapping, for `stands_in` as for the step.
- *A position from elsewhere* (a save, a spawn, a grant) is put on the grid when it enters, and then asked whether it overlaps.

*Checked:* the marks' rule and the collider's agree on all 63 million middles of each field, and on level ground that puts middles at exactly zero.

**The skin goes.** It kept a rounded sum from ending inside a face, and no sum is rounded now. `off_the_seams` loses its reason with it.

**Depths** are kept per chunk as its own 5×5×5 nodes, 250 bytes, borders included. A cell then never waits for a neighbour. The copies cannot drift apart, because an edit marks voxels and never changes a node.

**Edits.** One act marks up to seven voxels: a dig takes its slivers with it, and a placed block makes the ground under it whole. Prediction has to lay all of an act's marks over its replay, or none, and must get them from the same function as the server. Today's table keeps one voxel for each build. In this task the overlay is a test's; the client's is slice/faceted-ground's.

A placed block's ground may rise by up to a quarter of a metre into the feet of somebody standing there. The judge must ask `stands_in` of every voxel an act makes whole, not only of the block's.

*Alternatives.* `f32` planes need a tolerance and one fixed order in every caller, which is what L-6FAJBNIF3TNMU2FA warns of. `f64` moves the problem without ending it. Fixed-point velocity as well would be tidier, but would change the wire and content for no fault anyone has seen.

## 7. The reach of a step

What one step can read is bounded by speeds alone, whatever the ground:

- *To each side of the box:* the way along both level axes added, because what one axis has left may be turned onto the other; half the fall, because a facet of angle *a* turns a fall into sin *a* · cos *a* of it sideways, at most a half; 1/64 m for the question of section 2; and a voxel, because the level is asked of whole voxels under the feet.
- *Below:* the fall, the way down along both axes at the limit, one part, 1/64 m, and two voxels for the level.
- *Above:* a jump's first tick, the way up along both axes at the limit, one part, the highest step, and a voxel.

*Checked:* no read outside it in 10.6 million ticks and all the hand-made grounds, throws and falls at 64 m/s among them. Such a fall was turned 0.74 m sideways in one tick, where today's bound allows only for walking speed.

This box is what `StepBox` declares, what the server waits for before it steps a body, and what the gathered cells can hold. With today's content (5 m/s, a fall of 50 m/s, 30 Hz) that is at most 3 by 5 by 3 cells. A step reads 12 at most and 4 at the median, so cells are fetched when first met and kept for the step. The capacity is worked out from content at load, and content whose box does not fit the chunks held around a body is refused there. A read outside the box counts as solid, and is counted.

## 8. Cost

Of 256 bodies, 60 ticks each, all walking:

| a step | rough | rough, edited | calm | calm, edited |
|---|---|---|---|---|
| sweeps, player: mean / median / p99 | 18 / 15 / 71 | 15 / 11 / 77 | 17 / 15 / 37 | 13 / 9 / 37 |
| sweeps, hunter: mean / median / p99 | 13 / 12 / 68 | 12 / 9 / 71 | 12 / 12 / 36 | 10 / 9 / 32 |
| different cells, hunter: median / p99 / most | 4 / 8 / 11 | 4 / 12 / 12 | 4 / 8 / 12 | 4 / 10 / 12 |
| tetrahedra, hunter: mean | 120 | 302 | 98 | 246 |

Times on gpc21 at a load of 50 to 60, today's and the new in turn, in µs. **They judge nothing. They are a warning.**

| | today, median / p99 | rough | rough, edited | calm | calm, edited |
|---|---|---|---|---|---|
| 256 hunters' turns with the jump | 143–243 / 241–425 | 1,589 / 2,414 | 2,729 / 4,470 | 1,900 / 2,189 | 3,271 / 4,386 |
| a replay of 12 | 4–5 / 12–13 | 43 / 207 | 59 / 359 | 49 / 150 | 72 / 287 |

So the plain version adds some 1.4 to 3 ms for 256 hunters at the median here, and 2 to 4 ms at p99, against a limit of 1.3 ms and a stop at 2.6. A replay's p99 is over its limit of 167 µs on three of the four grounds, and over the stop at 334 on one. The rules of this round cost about twice the first round's, chiefly for the parts of section 4. **Unless the reference machine is much faster, the plain version misses the limit, and the choices below are needed and not optional.**

| Choice | Saves | Costs | Verdict |
|---|---|---|---|
| Gather each cell once a step | most chunk lookups: some 30 visits become 4 to 12 | a fixed array on the stack, bounded by section 7 | do it first |
| A flag for each cell: all solid, all empty, mixed, marked | the nodes and tetrahedra of most cells, and the feeling for a step where nothing near is built or dug | 16 bytes a chunk, and a marked bit | do it; the prototype has it |
| Find the contact by the depth's tangents, not by halving | up to 20 evaluations a contact; the result is the same, since the two places beside it are checked | a division | do it; the prototype has it |
| In a marked cell, ask the whole cell before its voxels | much of what edits add: 2.5 times the tetrahedra | one more test for each such cell | next; not tried |
| Skip the feeling where the last tick was stopped by the same thing at the same place | much of the tail, which is bodies pressed against something | what stopped it kept with the body, and dropped on an edit | next; not tried |
| A body at rest whose cells did not change is not stepped | nearly all of an idle body's step | a stamp of edits to compare | if a gate needs it: hunters move |
| Parts of 1/8 m instead of 1/16 | about a fifth of the sweeps | a coarser grain of the slope rule | only if a gate needs it |
| Step far hunters every other tick | half | jerky mobs, and jumps on promotion | no |

## 9. The reduced tier

A mob there should ask the same sweeps of the same cells, and section 2's question for its promotion. Its ground then differs from the near mob's in where cells come from and in nothing else, and it cannot jump when a player comes near.

- *What it reads:* the eight nodes of a cell, and the marks saved for its chunk. Where nobody holds the chunk the nodes come from the generator, a pure function of seed and place, so a cell costs at most eight evaluations and no voxels.
- *The bound* becomes a count of cells and not of voxels, as reads are what the tier's budget counts. A walking step met 4 cells at the median and 12 at most. How many cells a tick 500 voxel reads are worth can only be said once the generator's integer nodes exist.
- *The memo* keeps cells instead of voxels: 64 cells cover what 4,096 voxels do now.
- *Longer pieces:* the tier will move a walking body several ticks' way at once; its falls go a tick at a time today. The parts of section 4 make a long leg keep the same limits as a short one, which was checked at 0.9 m. A piece may step up once, so it should be at most 1 m.

## 10. Who asks the step and its questions

| Caller | Asks |
|---|---|
| `server/src/sim.rs`, player and `step_mob` | `step`, `stepping_mode`, `jump_clears_step`, `held_to_speeds`, `StepBox::of` |
| `server/src/sim/reduced.rs` | `step` (falling), `overlaps_solid`, `rests_on` |
| `server/src/actors.rs`, rejoin and spawn | `overlaps_solid`, `rests_on`, `stand`, `reach_columns` |
| `server/src/nav/graph.rs`, `nav/class.rs` | `Collider` directly (routes, off for the zombie) |
| `server/src/residency.rs`, `residency/step_box.rs` | answers `Solids` and `Ladders`; the box a step reads |
| `core/src/world/slope/reach.rs` | the step's reach, for `StepBox` |
| `core/src/predict.rs`, `predict/view.rs` | `step` and `stepping_mode` in the replay, over predicted edits |
| `core/src/predict.rs`, `holds_box` | which chunks a body's box touches, before the client steps it |
| `core/src/predict/view.rs`, `crowded` | how far another body may have come since it was last told of |
| `core/src/build.rs` | `stands_in`, `stands_within`, for the server's judge and prediction's |
| `core/src/content/habitus.rs`, `validate_against_tick` | whether a tick's movement fits the held chunks, and whether it moves at all |
| `core/src/movement/climb.rs` | `Collider`'s slide, rest and overlap, on ladders |
| `capi/src/actors.rs`, `capi/src/remotes.rs` | the ladder seen; easing of a step |

What changes for them later:

- `StepBox`, `reach.rs` and `validate_against_tick` take the bounds of section 7. Today's sideways bound goes by the horizontal speed alone.
- `holds_box` must take the box in whole units, and a chunk that only the question of section 2 or the level reads has to be held too.
- `crowded` goes by `highest_speed`, which leaves falls out as the world's doing. On facets a fall goes sideways, by up to half its speed, so that has to be in it.
- `rests_on` in the reduced tier becomes section 2's question.
- A mob jumps only over what the step refuses, so `jump_clears_step` must ask the step and not the step height. The prototype's hunters did.
- D-BWD3ZZNLOFHRNKOO eases a rise of up to a step and takes a higher one for a teleport. That bound becomes two voxels.

## 11. Proof beside main

**Where it sits.** A new module, `core/src/movement/facets`, with its own trait for ground that answers with cells. Nothing in the server, the client or prediction calls it. `core/src/movement.rs` is not edited except for the line that declares the module, and what the module needs from it is reached from there. That main's step is untouched is shown by that diff and by main's own tests of it.

**What it runs on.**

- Two patches of the trial's nodes, rough and calm, each 64 by 32 by 64 voxels and holding the cave's mouth or the overhang, as `i16` files of about 5 kB. A throwaway program writes them from the trial once, and none of its `f64` code comes along. The files hold nodes only: the acts are written out in the tests as marks.
- Foam: nodes from an integer hash of a seed, for the random check.
- Small hand-made cells for the table: one plane, a ridge, a valley, a roof.

**Server and prediction.** Two grounds hold the same nodes and marks, one as a store of chunks and one as another store with an overlay. The same inputs run through both, with an edit arriving in the middle and the replay starting from an earlier state. The states must be equal bit for bit.

A store that always answers would leave out what goes wrong in play. So the overlay's store can also hold a chunk back, and three more cases run:

- an act whose marks lie in two chunks;
- the same act while one of the two chunks is not there: the replay is broken off, the state and the pending judgements are what they were before it, and once the chunk arrives the retry equals the server;
- for each mark of an act, an input path that goes otherwise if that one mark is missing.

This proves the shared step, over edits. It is not evidence that the client's prediction works, which slice/faceted-ground has to bring.

**Another host** is CI's Windows job. It runs a short list of tests by name, so the hash test's name goes into both of its lists, the filter and the check of the log that fails when a named test did not run.

## 12. Tests

Each is first run with its fault put in, and must fail. A fault that leaves its test green sends the test back, not the fault. Those marked † were tried in the prototype with the fault named, and each failed as it should.

| Test | Place or claim | Fault it must catch |
|---|---|---|
| greatest depth against a brute search, random | exactness | one tetrahedron's axes swapped |
| the box is clear after every step, random walks on both patches and in foam, all habitus | no sinking | a contact one unit too far |
| † a run at 64 m/s at a wall one voxel thick, a fall onto one voxel: the body is on the near side | no passing through | a sweep that looks only at its end |
| † a diagonal walk down 40° is grounded in every tick; the same with the second leg stopped by a block | following the ground | put down once a tick |
| † a passage at 45° with 0.02 m to spare is walked up and down without a jump, at nine tenths of open ground's pace | low passages | a climb that gives up at the roof |
| the same dug room in solid, steep, upright and overhanging field, and across a chunk's border | cut faces | a cut judged by the gradient behind it |
| middles and box faces at a depth of exactly zero, on both sides of a chunk's border | the convention | zero filled for marks, open for bodies |
| 51° never bears and 49° always does, at 10, 30, 60, 120 and 1000 Hz | standing | a wedge told by how far a tick sinks |
| a wedge is stood in and jumped out of at the same rates, and promotion agrees in every tick | sticking, promotion | promotion that asks only the first half; a slide that takes all the room to the side |
| a stand on two facets, a ridge narrower than the box, facet and cube | standing | bearing judged under the middle of the feet |
| 49° is walked up and 51° is not, on eight headings | the limit | the limit taken for each axis alone |
| a steep strip between level pieces, at 0.17 m and 1 m a leg | the limit along a leg | only the leg's end asked |
| a leg of 1 m at one cube and at two, and off one | long legs | a lift by the whole leg; following the ground without a bound |
| on calm ground with no steep facet within reach every walk goes on | sticking | a climb held to the slope of the facet it met |
| a body pressed at 45° on a steep facet turned from the axes moves along it | sliding | no turn along the level line; the wrong axis first |
| a fall onto steep ground slides to the foot and then stands | steep, falling | a steep facet that bears |
| facets of 45° and 55° in turn, walked from below and slid over from above | alternating | an average over the leg |
| one block, two blocks, in twelve heights over the ground, four sides, both patches, player and all mobs; success is standing on that cube | the count | a step by height |
| ground 0.65 m over a layer: holes one and two deep, one filled again by half, a floor partly blocks | slivers and refilled holes | dug marks counted without asking the field |
| a slab one voxel up; a block on the side of steep ground | hanging blocks | cubes counted instead of voxels |
| a kind with a low `step_height` at one cube | content's limit | the count given to every kind |
| rows of one and of two, pressed on at 45° | a mob along a wall | put down once a tick |
| a rim of 0.65 m under a roof at 2.5 m, for 1.8 m and 1.9 m of body; a dug tunnel 2 m high, level and stepped; under the overhang | roofs over steps | a lift to fixed heights |
| off a cliff: grounded until the last corner leaves | cliff edges | following the ground without a bound |
| a gap one unit wider and one narrower than the box | gaps | a skin left in |
| the least speed content may set, at the fastest tick | slow movement | content let in that moves less than a unit |
| a block's ground made whole under somebody's feet; a body inside the ground can leave | edits | the judge asks of the block alone |
| the replay equals the server's step, with section 11's cases | determinism | half of an act's marks laid over; a broken-off replay that keeps its state |
| the walk's hash, on Linux and Windows | another host | a rounding order that differs |
| every step reads only within its declared box, a fall at 64 m/s onto 51° at a chunk's edge among them | the reach | sideways by walking speed alone |

Random checks run with a fixed seed in the suite, and longer by hand with others.
