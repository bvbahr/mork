# Design: a player lies down

For the coder who builds it; the steps are in `PLAN.md`. "Read" means read in the code, not tried. Counts come from two
trials that are never merged: `trial/prone-crawl` (the ground under a body) and `trial/prone-body` (its boxes).

- **What collides stays the standing box, always.** Lying changes eyes, speed, pose, hits, sight and light. So one lies
  only where one could stand, a zombie comes as near as to somebody standing, and getting up always has room.
- **Lying down, lying and getting up are three movement modes**, so others are told each and the client predicts them.
- **One function lays the body along the ground.** Picture, hits, sight and light all take it from there. It keeps its
  whole length, at a wall too.
- **The shipped player can lie only once all of that is there.** Low gaps and crawling zombies are part two (section 7).

## 1. The stance

| Mode | Value | Eyes | Ends |
|---|---|---|---|
| `LyingDown` | 4 | sink evenly | after `down_s`, in `Prone` |
| `Prone` | 5 | 0.29 m | by an action |
| `GettingUp` | 6 | rise evenly | after `up_s`, in `Walk` |

`ActorState` gets `changing: u8`, the ticks left of a change, else 0. One mode and the ticks was the option; then others
can't tell a change from its end, nor see one turned back. **The step decides**, on the server and in the prediction, as
for climbing. Two actions, `LieDown` and `GetUp`, say what is *wanted*, so one that comes twice does nothing; a toggle
would be turned round. In a tick the action comes first, then one tick is counted down, and at 0 the mode changes.
`stepping_mode` keeps the three while `Walk` is asked for, as it keeps `Climb` (read), and their admission is
`ByMovement`.

**Turned back halfway**, the new change has `ceil(new × (old − left) / old)` ticks left, of the two changes' whole
ticks. Down in 15 with 5 left becomes up in 30 with 20 left: the eyes are a third of the way up in both, and never jump.

**The key** (D-Q444HUINPIEZKE4O, D-OEGZ4WQCFBBA256A): C held for 0.5 s (`hold_ms`) lies down, held again gets up; the
client picks the action from its predicted mode. A tap does nothing yet. In flight C descends as today, so a row of
`KEYS[]` in `client/src/walk.c` must be allowed a level and a hold, each in its own context. A C that is down while the
context changes counts for neither until it is let go.

| What happens | What follows |
|---|---|
| lying down on a ladder, in flight, in the air | refused; a grab that is pending is given up |
| jump or grab in any of the three | nothing |
| a fall, or ground too steep (D-6ADMZFXJIZQU42TI) | the mode stays and a change runs on; the body is level in the air |
| flight granted and asked for (devtools) | flies at once, `changing` 0; there is always room |
| placed by the server, joining, a restart | stands, as `Pilot::restart` gets `Walk`. Nothing is saved, and `read_mob` refuses the three |
| a stall that drops actions; death | the wish is lost like a grab; the mode ends with the life |

**Speed** is 0.8 m/s in all three. Whoever runs into it slows by `prone.acceleration` and is heard until under 2 m/s,
some 0.3 s. That is meant, on both grounds: no clamp.

**On the wire** (revises D-WVI7RZ4E2DOVIKAN, which names the incarnation as what can give a bit; four are enough):

| Where | Now | Then |
|---|---|---|
| flags of the actor record | grounded 1, mode 2, incarnation 5 | grounded 1, mode **3**, incarnation **4**; still 36 bytes |
| input: keys byte | jump, descend, grabbing, action 2, free 3 | action **3**, free 2 |
| own header: climb byte | pending 1, facing 3, idle 4 | top bit set: the other seven are `changing`; clear: as now |
| `Welcome`, once a session | an admission byte for each of 4 modes | for each of 7: 3 bytes more |

Actions: 0 none, 1 grab, 2 let go, 3 harm's push-off, 4 `LieDown`, 5 `GetUp`, 6 and 7 free. Mode 7 is the last one. The
reader refuses `changing` with a grab or a ladder, and in a mode that doesn't change.

**What others see of a change**: a client counts it itself, from the tick of the word that first tells the mode.

| Case | Shown | Wrong by at most, until the next word or mode |
|---|---|---|
| a player within 64 m (`near_player_m`), told every tick | from its tick | a tick for each word lost |
| one told in turn, every 15 ticks | begun halfway between the two words | 8 ticks, 0.27 s of the change |
| first seen in the middle of a change | begun halfway through it | half of it: 0.25 s down, 0.5 s up |
| turned back | from where it is shown, by the rule above | what it was wrong by before |

## 2. The body along the ground

`core/src/movement/lie.rs`, whole-number sweeps on facets, reckoned by server and client and never sent. State was the
option: it costs wire and can disagree with the ground after an edit.

1. Two rails, 0.2 m left and right of the player's position, with samples at 0, 0.4, 0.8, 1.2 and 1.6 m behind.
2. A sample looks for ground from 0.65 m over the last one found to 0.5 m under it, the first from the feet. With none
   there, or ground that starts higher (a wall), it is left out.
3. The *pivot* is the mean height of the two samples at 0 m, or the one there is, or the feet.
4. Pitch: for each distance with ground, its mean height less the pivot's, over the distance, with its sign. The
   greatest is taken: on a plane all are the same, elsewhere the body rests on what stands highest and bridges the rest.
5. Roll: the mean of right less left over 0.4 m, where both are there. Both stop at 50°; in the air both are 0.

**The body hangs on that**, eyes 0.29 m over the pivot, back along pitch and roll. The eyes that see and aim are at
`position` + 0.29 m. As the box rests on its uphill corner, they are higher than the drawn head by 0.11 m at 20°, 0.17 m
at 30° and 0.36 m at 50°, as for standing today (`slope_drop`, whose place the pivot takes).

**In a change it tilts**: `cos(tilt)` = (eye height − 0.29) / (1.708 − 0.29), and the ground's pitch and roll come in by
the tilt's share. The composer picks its blend from standing to `prone` by the eye height. In the trial, 1,000 blends of
the real poses, trunk and legs stayed one straight body and the arms swung out in front.

| Hit box: along, behind the eye | in front of the eye (down, when lying) | half width |
|---|---|---|
| head −0.14 to 0.28 m | −0.26 to 0.10 standing, to 0.16 lying | 0.12 |
| trunk and legs 0.16 to 1.77 m | −0.53 to 0.12 standing, −0.08 to 0.30 lying, by the tilt's share | 0.29 |
| arms, lying −0.48 to 0.36 m; in a change −0.48 to 1.04 m | −0.05 to 0.30; −0.27 to 0.70 | 0.35; 0.40 |

**These three boxes are the hit volume**, and every bone's box lay inside them. For the time of a change they are
generous, up to half a metre before the chest. One box was the option; it stands 0.5 m high over legs of 0.2 m. In
`Walk` the kind's box counts, as harm plans it. **At a wall** legs go in, and what comes out behind is drawn and can be
hit there; a shot still ends at the wall. **In a change with the feet uphill** they pass through the ground, in picture
and boxes alike: 0.24 m deep at most on 20°, 0.42 m on 30°, 0.85 m on 45°. Only a clip that bends the knees mends that.

**The turn is eased by one rule, and the server judges by the eased body**: the slope, as a direction in the world, by
12° a tick at most (360°/s), the pivot by 0.04 m a tick. So turning about on a plane eases nothing. Both sides run it on
ticks; the server keeps 12 bytes a player, unsaved. In 17,000 ticks of crawling on each ground, 99 of 100 turned by less
than 4.5° on natural ground and 31° on built-up ground, and the most was 50° and 87° (that fit still ended at walls).
Picture and judgement part when a client starts on the slope at once, at first sight or after lost words, while the
server still turns: **by 87° at most, for 8 ticks (0.27 s) at most**, and only as somebody goes over an edge.

**Yaw** turns with the look at once. Somebody told in turn who turns by 90° is drawn with the feet 2.4 m off for up to
0.5 s; within 64 m it is a tick. Limiting the turn makes the mouse slow; it is what to try if the look is disliked. On
blocks the same function reads voxel tops through `Solids`, and that reader goes with them.

## 3. Eyes, building, sight, light

**Eyes**: `eye_height(habitus, state)` in `core/src/movement.rs`, the one function that takes the state. These read the
field for an actor that is there, and take it instead (read): `core/src/build.rs` (`aim_from`, `aim_faceted`, an edit's
check); `core/src/predict.rs#aim` and `core/src/predict/view.rs` (the shown state, or the server's while fenced);
`capi/src/state.rs` (the aim and its fallback); `core/src/replica/lights.rs#LitActor::of`; `server/src/sim.rs` (`build`,
`perceive_targets`, the actors' light); `core/src/actors/{doll,rigs}.rs` (hold the lying eye to the pose within 1 cm,
D-2A5WZM4ZFZPHHUAU); `capi/src/{actors,remotes}.rs`, `client/src/{window_main,camera}.c`. Whoever reads the *box* as a
constant of the kind stays right. **The camera** sinks by the step lag, 0.5 m and more (`camera_on_player`). It is cut
to the eye height less 0.15 m, for camera and own body; standing never reaches that.

**Building** is allowed while lying and refused while changing, as the eyes move. No block goes where the standing box
is, so none low over a lying body's head. **Striking is refused** in all three: there is no clip, so nobody would see
the blow coming. The server answers with a reason of its own in `Denied`. Aiming a gun is harm's to decide.

**Sight** (D-U2CWQ3O45F3ORF2F): ten points on the same body, on the line from eye to feet, 0.2 m to each side, at 0 to
1.6 m. Each counts as its voxel, or the one above where that is solid; in a wall it is unseen. So a kerb hides whoever
lies. **Noise** (D-TDBHLMSH64FG3TOK): crawling and changing make none; landing and building do, as today.

**Light** (D-4OTYUR435IV4DNRU): the voxels are listed once a tick for each target. Every pass goes over the list, not
over a box, and the list helps tell whether a kept light still holds. The *lit* box holds the list **and the eye's
voxel**, or `light_told` would drop the player's own lamp. Client and server use one function.

**Can a zombie reach whoever lies?** Wherever it reaches one who stands there: place, box, `at_reach` and the walk are
the same. In the trial it failed 19 of 400 times for both, on calm natural ground.

## 4. The pose

There is `prone`, one still pose: eye 0.292 m high, hands 0.46 m ahead of it, feet 1.72 m behind. A crawl, lying down,
getting up and a blow from the ground are missing (a free library has a `LayToIdle`, which I haven't looked at). Until
then the body glides, and a change is a blend. A glide has read badly before, so the crawl is the first clip to make.
The composer gets a `prone` weight like the one for `airborne`, and the root turns about the pivot. The shading bound in
`table.rs#pose_actor_with` starts at the feet and must go lower; the culling box (`actors_cull_box`) already does.

## 5. Values

All in `prone`, an optional part of the habitus like `climbing`. A doll without the pose can't have it.

| Value | Player | Refused |
|---|---|---|
| `eye_height` | 0.29 m | 0.25 m or less, so that it is never in the ground's voxel; over the standing one; 1 cm off the pose |
| `speed`, `acceleration` | 0.8 m/s, 10 m/s² | 0; a speed over `walk_speed` |
| `down_s`, `up_s` | 0.5 s, 1.0 s | under 1 or over 127 ticks at the server's own rate (`validate_against_tick`) |

## 6. What it costs

The worst siege stands at 7.5 to 7.8 of 8 ms, so nothing is added for each hunter: ten voxels to look at, not 16 to 20.
A lying player costs one `lie` a tick, 8 to 10 sweeps, about a walker's step. The light is one flood as today over a
longer box, which I can't reckon.

**`prone::bench`** (`server/tests/world/prone.rs`, on `support/world/pursuit.rs`, listed in `servers.txt`): rough
natural ground, eight players with lamps, 256 hunters, four sites; 3,000 ticks upright, then 3,000 lying on the same
tracks at 0.8 m/s, each getting up and lying down again every 20 s. It **fails** by what scenarios on the reference
machine fail by: 8 ms at p99, missed ticks, overruns. It is **void** unless every second of the lying phase has looks at
lying players who were lit and in sight. It counts looks, voxels, rays, floods and kept lights in both phases (new
counters). The difference to upright is reported and fails nothing.

## 7. Part two: under things, with zombies after you

If the owner wants low gaps: the box that collides goes down to about 0.6 m, in `Prone` alone.

- **It needs** a function that gives the box by state, beside `eye_height`; a second `Reach` for the kind on facets;
  room asked as getting up starts, and a notice when there is none; a byte in the save; zombies with the same modes, a
  crawl and a second class in the path search.
- **It must answer** from the review: 1 (a joiner seated lying must ask for `Walk`), 4 (a single block 0.70 m high stops
  a low box, as `feet_up` is cut to its height), 5 (a zombie's height alone doesn't prove that it comes after: low
  passages on slopes, with the real hunt), 8 (the test content's hunters), 10 (who reads the box: movement, facets,
  `predict`, `build`, `remotes`, `judge_support`, `rejoin_state`, and for zombies nav, states, doors and the reduced
  tier), 11 (a flight refused for room must not come later), 16 (an edit that overlaps is denied).
- **Part one leaves open** that function's place, no more. I found nothing that would be built twice.

## 8. For the owner

1. **Should low gaps come at all, with zombies that crawl in after you?** Without them lying makes one small and hard to
   see, but opens no way that is shut to whoever stands. I'd decide after playing this.
2. **May it first be played with a body that glides in a still pose?** Yes among ourselves, I'd say, and the crawl
   before others play it.
3. **May legs reach through a wall behind you, and be seen and hit from the other side?** I'd say yes. Else one can't
   lie down close to a wall, or needs a pose with the legs drawn up.

## 9. Where it meets others' work

| With | What |
|---|---|
| harm | **its history of poses must keep yaw**, and for a lying one the eased slope, pivot, mode and ticks left; the three boxes in place of its one 0.5 m high; push-off stays action 3; a free key bit for aiming; the climb byte is taken here; whether a grip holds somebody down; `lie` for whoever is down or dead |
| moving zombie | a gait that follows the way drawn, for the player's crawl; in part two the zombie's |
| air and sun, light | eyes and lamp at 0.29 m: long flat light over the ground; the listed voxels in `LitActor` |
| crouch | a tap of C, mode 7, actions 6 and 7. With one mode left, its change must be too short to need telling |
