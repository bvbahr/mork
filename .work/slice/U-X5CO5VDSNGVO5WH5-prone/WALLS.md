# No legs in walls

The owner's choice of 2026-12-31 for the living, built in PLAN.md's step 2. The down, the dead and the helped up are in
harm's DESIGN.md, "How a fallen body lies"; the reviews and the trial's code are on the shelf (`vehicles/prone/`). It answers
`walls-review-astra.md` and `walls-verify-astra.md`. Counted on `trial/prone-walls`: 88 real houses of 5 plans, two
natural fields, these strewn with blocks. "Read" means in the code; "reckoned", that nothing was run for it.

**In short.** Four pieces, as wide as what is drawn, lay the body, say whether it has room, and hold it there: one test
for lying down, turning, crawling and staying. A tick turns first, in small parts, then crawls with the turned body;
**the way gives in, never the turn**. No point of the drawn legs is ever outside of what is asked.

| New ground, in % | natural | strewn | 3 m about a house | in a house | there, slim boxes |
|---|---|---|---|---|---|
| lying down refused, place and heading drawn | 2–4 | 11–12 | 15 | **39** | 35 |
| places where none of 64 headings has room | 0 of 1,400 | 3 of 1,400 | 0 of 561 | 0 of 351 | 0 |
| 6 s of crawling stopped by the legs: ahead | 6–10 | 20–21 | 2 | **6** | 4 |
| the same: back; sideways | 11–18; 7–10 | 39–40; 43–48 | 25; 21 | **75; 60** | 74; 59 |
| the same stopped at an edge | 0–2 | 16–19 | 0 | 0 | 0 |
| a turn to a drawn look stops on its way | 4–9 | 23 | 16 | **37** | 34 |
| looks reached by turning on the spot: mean; worst tenth | 96–98; 85–98 | 86; 56 | 88; 63 | **67; 29** | 71; 33 |
| gets up by itself, times a minute (random crawling) | 0.3–0.7 | 0.4–0.9 | 0 | 0 | 0 |

The last column is the second version's body on the same places. The old ground is alike in houses and worse on natural
fields: 5 to 9 % refused, 12 to 14 stopped ahead, 20 sideways, 6 to 18 at an edge, 9 to 15 of the turns. *Not counted:*
trunks, edits, turns while getting up; of upper storeys only 9 places.

## 1. The body: four pieces, as wide as drawn
**What is drawn** (the pose's bones, lying): 0.17 m to each side as far as 0.78 m behind the eye, 0.23 m at 1.26, 0.27 m
at the feet. Shoulders, arms and hands are the standing box's. So the pieces are, behind the eye and to each side:
0.30–0.78 m, 0.175; –1.145 m, 0.23; –1.46 m, 0.255; –1.74 m, 0.275, half a centimetre more than is drawn. Half length
and half width add up alike, so aslant none is the largest. Each kind has its own measures (`lying`).
1. **Each piece is asked by the smallest upright box round it as it lies turned**, 0.25 mm more on each side. Along a
   wall that is the piece itself; aslant, up to 0.26 m more at its corners.
2. One box more, under the eye, comes down onto the ground: the pivot, from 0.02 m over the feet to 0.75 m under them,
   and level with them where there is no ground. Harm tells it of the fallen in that range.
3. Each piece's box, 0.1 m high, starts 0.75 m over the line laid so far and comes down to 0.5 m under it: **one look,
   no second question. What it meets in the first 0.1 m is a wall.** What it meets below raises the line, up to 50°;
   over that by more than 0.12 m is a wall too.
4. *Pitch* is the greatest slope found. *Roll* comes from two samples, 0.2 m left and right, 0.75 m behind, never for
   the room.
5. **The drawn body hangs lower than the pivot found.** The box under the eye rests on its uphill corner, as the pieces
   do. So its half extents along x and z, each times the body's own slope that way, come off the pivot. *Reckoned* for
   even slopes, all headings: the pitch is then never too low for the ground, and too high by at most 0.7° on 10°, 1.4°
   on 20°, 2.1° on 30° and 4.3° on 50°, most where the slope runs across the body. The feet hang 0.13 m over it at most.

*Shown:* 1,000,000 drawn posts of 62 mm, and 416,106 places among the game's real posts, panels and blocks, against the
exact turned shape: **0 wrong** (the slim boxes: 16,002). "No room" though free: 2 %, among real ones 5 to 6.

## 2. A tick
1. **Lying down is the tick itself, tried lying, from the input's yaw**. If that ends in getting up, it is refused, and
   one makes the standing step. *Turned back while rising:* first the whole body at the accepted yaw, then the tick;
   without room one rises on. *Shown:* 292,015 with drawn old and new looks, 255,371 turned back: **0 raised or stopped
   on the tick**, 2 raised on the next one.
2. **The turn.** From the accepted yaw the shorter way to the asked one, in parts of 7.5°, at most 8. **A part is asked
   by one box a piece round both of its ends** and what bulges between them (radius × (1 − cos 3.75°), 4 mm). It ends
   before the first part without room. So 60° a tick, 1,800° a second; a faster flick comes out shorter. The end is
   `state.yaw`, and `Held` takes it on both sides after each step made (a new `Held::accept`), never after a try.
   *Shown* against the swept shape, touching included, 3,636,708 turns: **0 wrong**; asking only the ends, 726.
3. **The way, with the turned body.** One step. Without room where that lands one stands still instead: the step again
   with no wish and no sideways speed, if need be with the yaw one had before. The stance's ticks count once. Without
   room even so, one **gets up by oneself**.
4. **Coming down.** At most 0.65 m **from where one left the ground**, else it is an edge and there is no room. How far
   one has fallen needs no new state, it follows from the speed one falls at, `v·dt·(v/(g·dt) + 1)/2`. It is asked with
   the step's own look down (`Collider::fall`). If the whole drop is over 0.1 m there is no steering and no sideways
   speed **until something bears one**. *Shown* on drops of 0.5 m, 25,000 crawls at full speed for each limit, off a
   floor, a shelf and a panel's edge: with the most allowed one unit (2⁻²⁰ m) under the drop **0 went over; at the drop
   and one unit over it 13,312 did, none too deep, none steered**.
5. **The client's look** is the same walk (a new call for `walk.c`), **anew for every frame from the prediction's cursor
   as it is then**: the last predicted step's place, accepted yaw and ground, never from the last frame's look. Asked is
   the look last shown plus the mouse. After a step, a folded input, a word or an edit it is walked again before it is
   shown; the input carries what was shown; a frame of several ticks walks for each. Only a correction takes it back.

## 3. Getting up
**What is still stretched out is held.** Tilted by `t` the body reaches 1.74 m × sin `t` behind the eye; a piece counts
while its near end is within that. Turn and way go as in 2 with those pieces, and the rise never waits. **By itself** it
happens after a slide on steep ground, or an edit. Until harm's slumped pose is there, the legs are in the wall while
they draw in, 1 s at most. A mob's hold doesn't stop it.

## 4. What others are told
**The living who lie by choice stay derived**, by both sides at the *told* place; step 1's wire stays. Until an edit or
the ground has arrived, picture and hit differ in slope alone: a voxel dug from under the toes is 0.5 m there, one right
behind the hips up to 1.9 m. **A shot goes by the server's numbers of its tick**, kept in the history. **Left open for
harm:** the pitch's two bytes for the down and dead, −256 in a change, each kind's measures (arguments).

## 5. Ground nobody has read, and building
- **No third answer is needed.** The server steps nobody whose chunks aren't held, and a replay that meets such a chunk
  is thrown away and shows the server's word (`sim.rs#step_held`, `predict.rs`, `terrain.gap()`; read). So
  `Reach::step_chunks` and `holds_faceted_box` get the stance; in the three modes, **or with a wish to lie down**, they
  take from the feet 1.85 m to each side, 3.2 under and 2.7 over, plus the way; the old ground's `holds_around` has
  them. The notice "No room to lie down" (`text.json`, `ui_view_model.c#ui_view_notice`) is for a refusal without a gap.
- **`Occupied`** also counts the four pieces, 0.4 m high, of whoever lies, in `build.rs#judge` and `#plan_faceted`.
- **A client that isn't sure** (`predict/view.rs#crowded`, `#crowded_faceted`) takes 1.8 m to each side of the feet of
  anybody not dead whose kind can lie, 2.9 under and 2.5 over (these two reckoned), **and adds the way** its speed makes
  in the time. *Shown,* 88,808 tries in somebody's legs: **0 thought free**; the larger of the two alone, 3,161.

## 6. What it costs
A body is 5 looks. **Whole ticks**, measured alone on the reference machine, all they ask and read included:

| A tick of one player | bodies, steps | strewn, µs | in a house | replay holds, ticks |
|---|---|---|---|---|
| crawls straight on; turning too | 1; 2, 1 step | 7; 12 | 3; 4 | 130; 85 |
| pushes against a wall and turns into it | 3 to 4, 2 steps | 13 | 6 | 45 |
| flicks | 9, 1 step | 47 | 14 | 25 |
| **all that can meet**: rising, down again, a flick, no way, no stay | 12, 3 steps | 50, 1 in 100 over 117 | 15 | 17 |

- **The dearest tick is 144 µs** (three runs, one outlier of 182), with the slim boxes 121; in a house 38, was 33.
- *The replay* is charged 4 units a look, 2.3 µs at its price of 0.58, and some 10 a step: 290 for the dearest tick. A
  look costs that at the dearest place, 0.6 on natural ground, 1.1 strewn. All is charged, tries thrown away too. Spent,
  it shows the server's word, as today after 28 steps in a gully.
- *Eight at walls:* 0.10 ms, all in the last row 0.40, each at the dearest place 1.15. **The siege leaves 0.2 to 0.5 ms:
  eight at walls fit, eight flicking on strewn ground with falls beside may not.** 8 ms is claimed only once it has run.

## 7. The step
**One, between step 1 and the body.** New `movement/lie.rs`; `movement.rs`, `prone.rs`, `held.rs`,
`facets/{step,reach}.rs`, `predict.rs`, `predict/view.rs`, `build.rs`, `capi`, `walk.c`, the notice. **Before the merge
the siege runs with eight at walls, flicking on every tick**, and with harm's falls once they are there. *Given up
first:* the falls (half a tick's), then the parts of a turn. Tests, on both grounds, each with what makes it fail:
- *drawn posts of 62 mm, 0.3 to 1.74 m behind and at every offset beside, all headings, against the exact shape: none
  let through*; pieces 0.2 m narrow. *Sill, kerb, bank of 0.6 m: room*; every edge a wall;
- *the same for turns, grazing ones too, inputs skipped, the opposite side asked*; only the ends asked;
- *a clear new look, a wall at the old one, both on the tick one lies down: down, there; back from rising with a wall at
  the accepted look: goes on rising*; the turn from the old yaw. *Cross slopes, stepped banks: not raised on the next*;
- *a refused turn, then a decoded word, silence, stale keys, the wall gone: both sides alike*; the asked yaw kept;
- the frame's look: *ten frames in a tick*, *three ticks in a frame*, *a correction and an edit amid a turn: what a step
  takes is what was shown last*; a walk from the last frame's look;
- *first tick of getting up, half of it: a turn and a move back stop at the wall, up after `up_s`*; no hold, or a wait;
- *0.65 m less one unit, that, one more; a narrow shelf; off it at full speed: over, over, not; steers once borne*; the
  drop left alone asked. *Ground dug away; blocked all through `LyingDown`: falls, `Prone`*; the old state given back;
- *a missing chunk only the legs reach, for one who lies or asks to: no notice, nobody gets up*; unread is a wall;
- *a block at another's feet, one that fills a second voxel: refused; one heard late who turned: not sure*; the larger
  alone;
- *a replay spent by the dearest tick over and over, in a gully, recovers on the next word*; a try not charged.

## For the owner, to know
In a house four of ten places and looks refuse lying down, and one turn in three stops at a wall. Nobody crawls down
more than 0.65 m. A very fast flick comes out shorter. A block set close to somebody shows a moment later.
