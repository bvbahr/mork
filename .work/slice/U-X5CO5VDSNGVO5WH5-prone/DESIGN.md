# Design: a player lies down

For the coder who builds it; the steps are in `PLAN.md`. "Read" means read in the code, not tried. Counts come from two
trials that are never merged: `trial/prone-crawl` (the ground under a body) and `trial/prone-body` (its boxes).

- **What collides stays the standing box, always.** Lying changes eyes, speed, pose, hits, sight and light. So one lies
  only where one could stand, a zombie comes as near as to somebody standing, and getting up always has room.
- **No legs in walls** (the owner, 2026-12-31): the ground and what is built must also leave room for the legs. Without
  it one doesn't lie down, turn or crawl that way. `WALLS.md` is that design, and where the two differ it holds.
- **Lying down, lying and getting up are three movement modes**, so others are told each and the client predicts them.
- **One function lays the body along the ground**, from its state and the ground alone. Picture, hits, sight and light
  all take it from there, always at its whole length.
- **The shipped player can lie only once all of that is there.** Low gaps and crawling zombies are part two (section 7).

## 1. The stance

| Mode | Value | Eyes | Ends |
|---|---|---|---|
| `LyingDown` | 4 | sink evenly | after `down_s`, in `Prone` |
| `Prone` | 5 | 0.29 m | by an action |
| `GettingUp` | 6 | rise evenly | after `up_s`, in `Walk` |

`ActorState` gets `changing: u8`, the ticks left of a change, else 0. **The step decides**, on the server and in the
prediction, as for climbing. Two actions, `LieDown` and `GetUp`, say what is *wanted*, so one that comes twice does
nothing; a toggle would be turned round. In a tick the action comes first, then one tick is counted down, and at 0 the
mode changes. A mode that doesn't change has `changing` 0, whoever set it.

**One piece of stance code** (`core/src/movement/prone.rs`) serves both grounds. It runs before climbing is admitted: in
`movement.rs#step` and `facets/step.rs#step_actor_gathering`, each before its `climb::enter`. It takes the two actions
and holds back the jump. **Every other action goes on as it came**, harm's push-off too; a grab ends in `climb::enter`,
which takes one in `Walk` alone (read). Both `stepping_mode`s keep the three while `Walk` is asked for, as they keep
`Climb`, `facets/questions.rs#bears` takes them like `Walk`, and their admission is `ByMovement`.

**Turned back halfway**, the new change has `ceil(new × (old − left) / old)` ticks left, of the two changes' whole
ticks. Down in 15 with 5 left becomes up in 30 with 20 left: the eyes are a third of the way up in both, and never jump.

Also, where the table and the text say nothing:

- A kind with no `lying` that is set to one of the three walks: it has no body to lie with.
- Lying down is refused whenever not grounded, so also turning a getting up round in the air.
- `LieDown` gives up a pending grab whether or not it lies down.
- The jump is held back where the mode is one of the three *after* the stance code, so on the tick a getting up ends it
  passes.
- In the air a lying body steers with `air_acceleration`; on the ground with `prone.acceleration`. One with no `prone`
  wants no speed and gets there by `ground_acceleration`.
- *Striking* is the unarmed strike, today at a standing plant alone (`Build::StrikePlant`): nobody can be struck yet.
  Breaking and placing are *building*.

**The key** (D-Q444HUINPIEZKE4O, D-OEGZ4WQCFBBA256A): C held for 0.5 s (`hold_ms`) lies down, held again gets up; the
client picks the action from its predicted mode. A tap does nothing yet. In flight C descends, so a row of `KEYS[]` in
`client/src/walk.c` gets a level and a hold, each in its own context. A C that is down as the context changes counts for
neither until let go.

| What happens | What follows |
|---|---|
| lying down on a ladder, in flight, in the air | refused; a grab that is pending is given up |
| lying down without room for the legs | refused, with a notice |
| lying where the ground or a block leaves no room any more | gets up by itself |
| jump or grab in any of the three | nothing |
| a fall, or ground too steep (D-6ADMZFXJIZQU42TI) | the mode stays and a change runs on; the body is level in the air |
| flight granted and asked for (devtools) | flies at once, `changing` 0; there is always room |
| placed by the server, joining, a restart | stands, as `Pilot::restart` gets `Walk`. Nothing is saved, and `read_mob` refuses the three |
| a stall that drops actions; death | the wish is lost like a grab; the mode ends with the life |

**Speed** is 0.8 m/s in all three. `walking()` asks for that speed and `prone.acceleration` by the state, on facets
through `Aim::of`. The reach stays the standing one: with 0.8 m/s in it, `Reach::hold` would clamp a runner at once. So
whoever runs into it slows down, and is heard until under 2 m/s, some 0.3 s. That is meant.

**On the wire** (D-WVI7RZ4E2DOVIKAN has it since):

| Where | Now | Then |
|---|---|---|
| flags of the actor record | grounded 1, mode 2, incarnation 5 | grounded 1, mode **3**, incarnation **4** |
| its two pitch bytes, in the two changing modes alone | pitch 16 | **ticks left 7, pitch 9** |
| input: keys byte | jump, descend, grabbing, action 2, free 3 | action **3**, free 2 |
| `Welcome`, once a session | an admission byte for each of 4 modes | for each of 7: 3 bytes more |

**Every record stays 36 bytes.** Actions: 0 none, 1 grab, 2 let go, 3 harm's push-off, 4 `LieDown`, 5 `GetUp`, 6 and 7
free. Mode 7 is the last one. The short pitch is −255 to 255 for a quarter turn either way, 0.35° a step, so at most
0.18° off. The reader refuses −256, the one value past the limit, and 0 ticks; over 127 can't be written. A change
with 0 ticks left has ended, so a step leaves none; an encoder handed one writes 1. **A change may last 128 ticks**:
the tick that begins it counts one off, and turning one back takes no longer than the whole change, so 127 is the most
ever told. **From step 3 on getting up takes 127 at most**: a rise that health starts is told in full, before its first
tick is counted (harm's DESIGN.md). So a server at 128 ticks a second refuses the player's 1.0 s; ours runs at 30.

**Who reads a told pitch** (read): the drawing of others, whose bend is out in a change (section 2); their lamps; and
the own replay, as the look held while no input applies, as no exact one is sent (`ExactBody`). No walk and no aim
starts from it: a build brings its own look. The next input or record puts it right. `Predictor::compare`, which counts
a replay that differs from what was shown, must compare it on that grid: where either pose's pitch came from such a
word with no input since, also past the change's end, and nowhere else.

**What others see of a change** is what the word says: mode and ticks left, also at first sight, turned back or after a
stall. From there a client counts on itself. So it can be wrong only by what happened since the last word: a tick within
64 m (`near_player_m`), 15 ticks for one told in turn, and as many more as words were lost.

## 2. The body along the ground

`core/src/movement/lie.rs`, whole-number sweeps on facets, reckoned by server and client and never sent.

Four pieces find the ground behind the eye and say whether the body has room, one box under the eye gives the *pivot*,
and two samples give the roll: `WALLS.md`, section 1. The pitch is the greatest slope found, so the body rests on what
stands highest and bridges the rest. Both stop at 50°; in the air both are 0.

**The body hangs on that**, eyes 0.29 m over the pivot, back along pitch and roll. The eyes that see and aim are at
`position` + 0.29 m, on the box's uphill corner: higher than the drawn head by 0.11 m at 20°, 0.17 m at 30° and 0.36 m
at 50°, as for standing today (`slope_drop`, whose place the pivot takes).

**In a change it tilts**: `cos(tilt)` = (eye height − 0.29) / (1.708 − 0.29), and the ground's pitch and roll come in by
the tilt's share. The composer picks its blend from standing to `prone` by the eye height. Gait, strike, the lower
body's turn and the bend by pitch fade out in the first quarter of the way down and come back in the last quarter up.

**Six boxes are the hit volume**: head, trunk with legs, each upper arm, each forearm with its hand. Their bounds follow
the tilt; `PLAN.md`, step 3, has the numbers. In the trial, from standing, every bone's box lay inside them on every
tick of both changes, and no point in them was further from a drawn bone than 0.21 m lying and 0.28 m in a change; in
today's standing box it is 0.36 m. So **a shot that passes every drawn bone by more than 0.22 m lying, 0.30 m changing,
must miss.** One box for both arms was the option; it takes in 0.47 m. Somebody who runs into it has a foot up to 0.44 m
outside for three ticks, as today some 0.6 m outside the standing box. In `Walk` the kind's box counts.

**At a wall** the legs have room or one doesn't lie there. Only one who has to get up because the room went has them in
it, for a second at most. **In a change with the feet uphill** they pass through the ground, in picture and boxes
alike: 0.24 m deep at most on 20°, 0.42 m on 30°, 0.85 m on 45°. Only a clip that bends the knees mends that.

**Nothing is eased, and nothing remembered.** Picture and judgement can differ only by the place and yaw told, and the
picture asks the same function for the place it shows between ticks. So over an edge the body turns at once. In 17,000
ticks of crawling on each ground, 99 of 100 turned by less than 4.5° on natural ground and 31° on built-up ground, and
the most was 50° and 87° (counted with the samples used before the four pieces). If that looks abrupt, the owner sees it
in step 3's pictures.

**Any body can be laid.** The function takes the body's measures as an argument: the eye's height, the six boxes, the
length its samples cover. They are the kind's `lying`, apart from `prone`, which lets it lie down by choice. A kind may
have the first without the second; the step then leaves it in `Prone`, and it can't move or get up by an action.

**Yaw** turns with the look, 60° a tick at most and only as far as the legs have room; the state holds the yaw reached.
Somebody told in turn who turns by 90° is drawn with the feet 2.4 m off for up to
0.5 s; within 64 m it is a tick. On
blocks `lie` reads voxel tops through `Solids`, and that reader goes with them.

## 3. Eyes, building, sight, light

**Eyes**: `eye_height(habitus, state, tick_hz)` in `core/src/movement.rs` is the one function that takes the state; the
rate gives a change's length, which the state doesn't hold. Judging an edit needs no rate (`resting_eye_height`), as
one in a change is refused before its eyes are asked. Whoever reads
the field for an actor that is there takes it instead; `PLAN.md`, step 1, names them. Whoever reads the *box* as a
constant of the kind stays right. **The camera** sinks by the step lag, 0.5 m and more (`camera_on_player`). It is cut
to the eye height less 0.15 m, for camera and own body; standing never reaches that.

**Building** is allowed while lying and refused while changing, as the eyes move. No block goes where the standing box
is, so none low over a lying body's head, and none where its legs are (`WALLS.md`, section 5). **Striking is refused**
in all three: there is no clip, so nobody would see the blow coming. The server answers with a reason of its own in
`Denied`, asked before whether anybody can strike, the cooldown and what is hit. The client plays no swing of its own
while lying or changing, also not for a build it may make lying, and none for a build sent behind a lying down that is
still on its way. Aiming a gun is harm's to decide.

**Sight** (D-U2CWQ3O45F3ORF2F): ten points on the same body, on the line from eye to feet, 0.2 m to each side, at 0 to
1.6 m. Each counts as its voxel. **It is lifted by one voxel only where its own voxel is the one in which the ground
under it lies** (how a point learns that is open since the samples went; the body's step settles it), and that voxel is
opaque: there the ground's voxel is taller than the ground. A point in a wall, in another block, or deeper in the
ground is never lifted, and one whose voxel is opaque in the end is unseen. The question is `opaque`, as
`cone.rs#line_of_sight_clear` asks it, not `solid`: behind glass one is seen. So a kerb hides whoever lies. **Noise**
(D-TDBHLMSH64FG3TOK): a step is heard by its speed, whoever takes it, so a crawl is silent for being slow and who runs
into lying down is heard until as slow (section 1); landing and building make theirs, as today.

**Light** (D-4OTYUR435IV4DNRU): the voxels are listed once a tick for each target. Every pass goes over the list, not
over a box, and the list helps tell whether a kept light still holds. The *lit* box holds the list **and the eye's
voxel**, or `light_told` would drop the player's own lamp. Client and server use one function.

**A zombie reaches whoever lies** wherever it reaches one who stands there: place, box, `at_reach` and the walk are the
same. In the trial it failed 19 of 400 times for both, on calm natural ground.

## 4. The pose

There is `prone`, one still pose: eye 0.292 m high, hands 0.46 m ahead of it, feet 1.72 m behind. A crawl, the changes
and a blow from the ground are missing, so the body glides, and a change is a blend. A glide has read badly before: the
crawl is the first clip to make. The composer gets a `prone` weight like the one for `airborne`, and the root turns
about the pivot. The shading bound in `table.rs#pose_actor_with` starts at the feet and must go lower.

## 5. Values

Two optional parts of a kind, in shared content. A kind without the pose can have neither, and `prone` needs `lying`.
The eye's height goes into `MorkHabitus`, as the client asks for it; the boxes stay in the core.

| Value | Player | Refused |
|---|---|---|
| `lying.eye_height` | 0.29 m | 0.25 m or less, so that it is never in the ground's voxel; over the standing one; 1 cm off the pose |
| `lying`'s boxes and length | section 2 | a lower bound over its upper one |
| `prone.speed`, `acceleration` | 0.8 m/s, 10 m/s² | 0; a speed over `walk_speed` |
| `prone.down_s`, `lying.up_s` (in `prone` until step 3) | 0.5 s, 1.0 s | under 1 or over 128 ticks at the server's own rate (`validate_against_tick`); `lying.up_s` over 127 |

## 6. What it costs

The worst siege stands at 7.5 to 7.8 of 8 ms, so nothing is added for each hunter: ten voxels to look at, not 16 to 20.
A lying player costs what `WALLS.md`, section 6, says, and one flood of light over a longer box. Eight who crawl or lie
at walls fit beside that siege by reckoning; eight who flick round on strewn ground may not. It is run before step 2
merges.

**`prone::bench`** (`server/tests/world/prone.rs`, on `support/world/pursuit.rs`): rough natural ground, eight players
with lamps, 256 hunters, four sites; 3,000 ticks upright, then 3,000 lying on the same tracks at 0.8 m/s. Each gets up
and lies down again every 20 s, **one player every 2.5 s**, so seven are always settled. It **fails** by what scenarios
on the reference machine fail by: 8 ms at p99, missed ticks, overruns. It is **void** unless, lying, 200 hunters or more
hunt on average over each window (`HUNTING_LEAST`, as in the pursuit), **each of the eight** makes at least 60 % of the
way it asked for in its ticks in `Prone`, and every second has looks at lying players who were lit and in sight. Looks,
voxels, rays, floods and kept lights are counted in both phases. The difference to upright is only reported.

## 7. Part two: under things, with zombies after you

If the owner wants low gaps: the box that collides goes down to about 0.6 m, in `Prone` alone.

- **It needs** a function that gives the box by state, beside `eye_height`; a second `Reach` for the kind on facets;
  room asked as getting up starts, and a notice when there is none; a byte in the save; zombies with the same modes, a
  crawl and a second class in the path search.
- **It must answer**: a joiner seated lying asks for `Walk`; `feet_up` is cut to the box's height, so a single block
  0.70 m high stops a low one; a zombie's low height doesn't prove that it comes after (the real hunt, on slopes); a
  flight refused for room must not come later; an edit that overlaps is denied; and everybody who reads the box.

## 8. For the owner

Low gaps, the gliding pose and legs in walls are answered (`vehicles/prone/prone.ask.json` on the shelf; `STATE.md` has
the answers). To know: in a house four of ten places and looks refuse lying down, and one turn in three stops at a wall.

## 9. Where it meets others' work

| With | What |
|---|---|
| harm | `lie` and this body's boxes for whoever lies, is down or dead (its DESIGN.md, "How a fallen body lies"). **Its history keeps the yaw and the form of everybody who lay**, in 28 bytes: a shot goes by the numbers of its tick (`WALLS.md`, section 4). Push-off stays action 3 and gets through in all three modes; a free key bit is left for aiming |
| harm brings | for each kind that can be down or dead without `prone`: the pose, its `lying`, and setting the mode |
| moving zombie | a gait that follows the way drawn, for the player's crawl; in part two the zombie's |
| air and sun, light | eyes and lamp at 0.29 m: long flat light over the ground; the listed voxels in `LitActor` |
| crouch | a tap of C, mode 7, actions 6 and 7. With one mode left, its change must be too short to need telling |
