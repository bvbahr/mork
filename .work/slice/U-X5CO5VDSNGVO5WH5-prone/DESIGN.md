# Design: a player lies down

2026-12-31. How a player lies down, crawls and gets up, for the coder who builds it; the steps are in `PLAN.md`.
Trials are on the branch `trial/prone-crawl` (`core/src/movement/facets/prone_trial.rs`), never to be merged. They
give counts, no timings. What I read in the code but did not try says "read". The tables are for looking up.

## In short

- **Lying is a fifth movement mode**, entered and left by the step on an action of the input, as climbing is. Nobody
  asks for it as a mode, so the client's replay predicts it.
- **The box that collides stays upright, narrow and as wide as before, only lower.** It doesn't turn. The long body is
  not part of movement.
- **The long body is reckoned, not stored**: one function in the core lays it along the ground, from place, yaw and
  ground. The drawing, the hits and the sight all take it from there.
- **Lying down takes 0.5 s, getting up 1.0 s**, counted in ticks in the state. Through both the standing box collides.
- **How low a gap one can lie in is content, and a safe spot is refused at load**: no kind that hunts and can't crawl
  may be taller than that gap. The slice ships 1.5 m. The last step makes it 0.6 m, when zombies crawl too (question
  1).
- **No byte more on the wire**: a mode bit taken from the incarnation, an action bit from the spare ones, the ticks in
  the climb byte.

## 1. The box that collides

A lying body collides as a box of the player's radius (0.3 m) with a lower height, `prone.height`. Its feet are the
player's position, and the eyes are over the position, as upright. The legs lie behind and collide with nothing.

| Option | Why not |
|---|---|
| low and wide (1.8 m square) | does not fit through a door of one metre; turns the player's *place* into something that needs room, so that lying down beside a wall pushes or refuses |
| a box that turns, or several | turning beside a wall must be swept or refused; the step, the reach and the nav classes all read one box with upright sides, on both grounds |
| **low and narrow** | the legs may go into a wall; section 3 deals with that in the drawing |

The trial walked each body 200 times for 6 s at 1 m/s on each ground. The share of the way made:

| Ground | upright | low | low, step 0.3 m | low and wide |
|---|---|---|---|---|
| natural, calm / rough | 94.1 / 93.5 % | 94.2 / 94.4 % | 94.2 / 94.4 % | 94.9 / 94.0 % |
| built on, calm / rough | 83.4 / 84.7 % | 82.9 / 84.4 % | 78.9 / 80.5 % | 86.1 / 84.4 % |

A low box doesn't get stuck on facets, nor take more sweeps than an upright one (10 to 12 a tick). On blocks it climbs
stairs and enters a gap of two; with a step of 0.3 m the first block stops it. So **lying keeps the kind's
`step_height`**, 0.6 m.

- **Wall, doorway**: as upright, at any angle. The head is 0.25 m ahead of the eye at most, inside the box's radius.
- **Ledge**: the box goes over the edge when its own ground ends, falls and lands lying.
- **Turning, or lying down, beside a wall**: always allowed, nothing is pushed. Lying down is never refused for want
  of room, as the low box is inside the standing one.

`facets/step.rs` reasons from content's `step_height <= height / 2`, which 0.6 and 0.6 break. I read the rule: the
feet are raised by at most `tall - 1` units, so a slice stays over them, and the headroom is swept apart. The trial
ran so. For the lying box the check becomes `step_height <= prone.height`, and the comment there is rewritten.

### Who reads the box as a constant of the kind

Geometry functions keep taking a `MorkHabitus` or a `Reach`. What changes is who hands it to them:

- `MorkHabitus::posed(&self, state)` gives the habitus as it collides in that state: itself, or with `height`
  replaced.
- On facets the server keeps a second `Reach` for each kind that can lie, beside `facet_reaches[kind]`, made at load.
- Eyes are read by `eye_height(habitus, state)`, never by the field, because they move while the box does not.

| Where | What it must do |
|---|---|
| `core/src/movement.rs`: `Collider::of`, `height_limits`, `jump_clears_step`, `stand`, `stepping_mode`, `overlaps_solid` | posed box; `stand` stays for the standing |
| `core/src/movement/climb.rs`, `facets/climb.rs`, `facets/flight.rs` | upright only, as neither starts lying |
| `core/src/movement/facets/{questions,reach,step}.rs`, `core/src/world/slope/reach.rs` | take the lying `Reach` |
| `core/src/predict.rs` (three places that read box or eye) | posed box, `eye_height()` |
| `core/src/build.rs`: the builder's eyes, and whom a block would bury | `eye_height()`, posed box |
| `core/src/replica/lights.rs#LitActor::of`, `core/src/world/light.rs#Body::of_actor` | eyes by state; the lying body's voxels (section 5) |
| `core/src/actors/{doll,rigs,manifest}.rs` | also check the lying eye against the lying pose |
| `capi/src/remotes.rs`: `probe_faceted_walker`, `slope_drop`, `buried`; `capi/src/actors.rs` (habitus for the client) | posed box; the state's eye height goes over the C API |
| `client/src/window_main.c` (`camera_on_player`), `client/src/camera.c` | eye height given, not read from the habitus |
| `server/src/sim.rs`: `perceive_targets`, `judge_support`, `build`, `compute_body_light_into` | posed box, lying body, `eye_height()` |
| `server/src/actors.rs`: `rejoin_state`, `rejoin_state_faceted`; `server/src/actors/shaft.rs` | a saved lying player is tried with the lying box first (section 2) |

These read only a mob's own box, so nothing changes until a mob lies (step 7): `server/src/nav/class.rs`,
`sim/states.rs`, `spacing/door.rs`, `sim/reduced.rs`, `sim/reduced/far.rs`, `sim/bashing.rs`, and `viewer_of` in
`sim.rs`. **Hunters assume nothing about a target's box**: `at_reach` is feet to place, `spacing` is between mobs, the
door search knows the mob's radius and height alone (read).

## 2. Lying as state

`MorkMovementMode::Prone = 4`, and `ActorState.changing: u8`, the ticks left of a change:

| Mode | `changing` | What it is | Box | Speed |
|---|---|---|---|---|
| Walk | 0 | stands | standing | walks |
| Prone | > 0 | is lying down | standing | crawls |
| Prone | 0 | lies | low | crawls |
| Walk | > 0 | is getting up | standing | crawls |

The standing box holds in both changes. So room is asked once, when getting up starts, and a change can be turned back
at any time without a test. The option was a box that grows by the tick, which can jam halfway. The eyes move evenly
over the ticks of the change; one that is turned back starts from the height they are at, with the ticks that are left
to it.

**Who decides**: the step, on the server and in the client's prediction alike. Two new actions of the input, `LieDown`
and `GetUp`, say what is *wanted*, so one that comes twice does nothing. A toggle would be turned round by a lost or
repeated one. Which of the two a held C means, the client decides from its predicted state.

**The keys** (D-Q444HUINPIEZKE4O, D-OEGZ4WQCFBBA256A): C held 0.5 s (`hold_ms`) lies down, held again gets up. A tap
does nothing yet and stays free for crouch. In flight C descends as before, so a row of `KEYS[]` in
`client/src/walk.c` must be allowed a level and a hold together; today "a row with an action has no level".

| What happens | What follows |
|---|---|
| lying down on a ladder, in flight, in the air | refused, nothing is told |
| lying down with a grab pending | the grab is given up |
| jump, grab, a build while changing; jump, grab while lying | nothing |
| falls, or slides down ground too steep (D-6ADMZFXJIZQU42TI) | the mode stays, a change runs on by its ticks, the body is drawn level in the air |
| no room to get up | stays lying, and is told (section 4) |
| flight granted (devtools) | stands up at once if the standing box fits, else refused; flying through needs no room |
| teleport, a placement by the server | stands, `changing` 0, so the place is searched with the standing box as today |
| death | the mode ends with the life; whoever comes back stands. A body that is down is harm's |
| water | there is none that one swims in; whoever builds it decides |
| a stall drops actions | the wish is lost like a grab; the server's state stays, and the player holds again |
| leaving and joining, a restart | the character's row keeps one byte, `lay`. Joining tries the lying box where they lay, and only then the search for a standing place. Halfway counts as standing |

Without that byte `rejoin_state` would put a player who left under a low roof on top of it (read). The save's `FORMAT`
goes up by one, and `read_mob` refuses `Prone` for a kind that can't lie.

**On the wire**, against L-ZAUYVHHOCIK5VDFF (some 5 bytes a build to spare for the busiest builder):

| Where | Now | Then |
|---|---|---|
| others: flags byte of the actor record | grounded 1, mode 2, incarnation 5 | grounded 1, mode **3**, incarnation **4**; the record stays 36 bytes |
| input: keys byte | jump, descend, grabbing, action 2, free 3 | action **3**, free 2, one of them for harm's aiming |
| own header: climb byte | pending 1, facing 3, idle 4 | top bit set: the other seven are `changing`; clear: as now |

Neither climbing nor a pending grab can be while changing, so the two share the byte. This revises D-WVI7RZ4E2DOVIKAN,
which names the incarnation as what can give bits; 16 incarnations are enough as an actor not told for the expiry's
time is forgotten. Three modes remain, one of them for crouch. Others get no ticks: a client sees the mode change and
plays the change from there.

**Left open for crouch**: a tap of C, a sixth mode, `posed()` and `eye_height()` that take the state, `changing` that
serves any two stances, and an action value (5).

## 3. Along the ground

`lie(position, yaw, ground) -> Lie { pitch, roll, length }`, in the core (`core/src/movement/lie.rs`), with integer
sweeps on facets. Both sides reckon it, nothing is sent. State was the option: it costs wire and save, and can
disagree with the ground after an edit.

The body is held at the eye. Lying down, the legs go back and the eyes sink straight down, so what the player sees
doesn't jump, and the doll already keeps the posed eye on the camera's vertical (`core/tests/first_person.rs`).

1. Two rails, 0.2 m left and right of the middle, sampled every 0.4 m from under the head to 1.6 m behind.
2. At each sample the ground is looked for from 0.65 m over the sample before to 0.5 m under it. Ground that starts
   higher than that is a wall: the body ends 0.4 m before it, and `length` says so.
3. Pitch: the steepest line from the ground under the head that touches the highest sample. Roll: the mean difference
   of the rails. Neither is steeper than the walking limit, 50°; a drop that is steeper leaves the body level.
4. In the air, level.

So a body bridges a gully, lies over a ridge on its highest point and sticks out past a hard edge, as skelly's
`groundLie` had it. The head stays level, and the arms take up the difference.

The trial fitted it along some 17,000 ticks of crawling on each ground, at 8 to 10 sweeps each:

| Ground, calm / rough | pitch, median | turn in a tick, 99th | most | cut short | under 0.8 m |
|---|---|---|---|---|---|
| natural | 22° / 19° | 4.5° / 3.2° | 50° | 2.9 / 1.3 % | 0.8 / 0.3 % |
| built on | 20° / 18° | 31° | 87° | 20 / 18 % | 9.6 / 7.5 % |

The big turns are edges the head goes over, and lines that get steeper than 50°. Looking 0.5 m up between samples, not
0.65 m, takes a single block for a wall: 26 % cut short on the calm built ground, not 20 %.

So the drawing eases the turn, at 360° a second, as a climber's turn to the wall is eased (`capi/src/remotes.rs`). On
natural ground 99 of 100 ticks turn less than one tick of that. On ground with blocks on it the drawn body can trail
the reckoned one by some 0.1 s, at an edge by 0.25 s.

**Yaw**: the body turns with the look at once, for the server. A limit on turning in the step was the option; it makes
the mouse feel slow and is the fallback if the owner dislikes how it looks.

**Legs and walls**: where `length` is short, the legs are drawn up. There is no pose for that, so until there is one
they go into the wall in the picture. The hit volume ends at the wall, so nobody is hit through it.

**On both grounds**: on blocks the same function samples voxel tops through `Solids`. That is one reader, not a second
design, and goes with the old ground.

## 4. Getting up needs room

The step asks, on `GetUp`, whether the standing box fits at the position: `facets/questions.rs#fits` ("what a change
of size, such as crouch to stand, asks") and `overlaps_solid` on blocks. Only the world counts, as bodies don't block
one another today. The server's answer is the one that holds; the client asks the same of its own copy and shows it at
once.

The client shows "No room to stand up" for 2 s. The step leaves the refusal for the client's view and nothing on the
wire, as no state changed. The one notice line there is tells what kept a session short
(`ui_view_model.h#ui_view_notice`); this is a second, for play, with its text in `content/local/en.ts`. Harm will want
it too.

## 5. Eyes, reach, hits, sight, noise

**Eyes**: `prone.eye_height` 0.29 m, the pose's own (measured 0.28 to 0.30 m by adding up the pose's joints).
`validate_eye_height` holds it to the lying pose within 1 cm, as it does upright (D-2A5WZM4ZFZPHHUAU). Content refuses
0.25 m or less: half a block, so that the eye's voxel is never the ground's. On a steep slope the box rests on its
uphill corner, so the eyes may be 0.36 m higher over the ground than the drawn head. That is so for standing too.

**First person**: the near plane stays at 0.05 m and the clearance at 0.1 m (D-AU2CCJZVZMBZ6TH4): the eye is 0.29 m
over the ground and 0.3 m from any wall. Looking up or down past what the neck gives moves the head alone. The own
legs are behind the camera.

**Building** is allowed while lying, not while changing: it needs only eyes, a look and `reach`, and all follow
`eye_height()`. Refusing it would need a rule and a notice. Reach stays 5 m from the eye. **Striking is refused**
while lying and changing, the one strike there is today (`Build::StrikePlant`) with it: there is no clip of a blow
from the ground, and others couldn't see one coming. The client sends none, and the server answers with a reason of
its own in `Denied`, as it does for a build while changing. When harm brings guns, it decides aiming while lying.

**The hit volume** is the lying body: a box 0.5 m wide and 0.35 m high along the lie, from 0.25 m ahead of the eye to
`length` + 0.15 m behind, given by the core beside `Lie`. Harm plans the habitus's box for the upright and a box 0.5 m
high for the lying; it should take this one, and its history already keeps whether somebody lay. The test holds the
drawn bones to the volume. Regions such as the head are harm's.

**Sight** (D-U2CWQ3O45F3ORF2F): the same body, as voxels. At each of the ten samples it is the voxel 0.35 m over the
ground, or the one above where that is solid, because `line_of_sight_clear` never sees a solid voxel
(`core/src/world/cone.rs`). `Body` gets a mask over its box, at most 5×5×5, so a `u128`. An upright body has 16 to 20
voxels, a lying one at most 10, and at the ground. So grass, a kerb or a low wall hides somebody who lies, and nothing
else is needed to make lying quiet to the eye.

**Light at the target** (D-4OTYUR435IV4DNRU): the same body, once a tick. Client (`LitActor`) and server use one
function.

**Noise** (D-TDBHLMSH64FG3TOK): steps are heard from 2.0 m/s. Crawling at 0.8 m/s makes none. Lying down and getting
up make none. No code.

### Can a zombie reach whoever lies?

On open ground, yes. In the trial a player went 8 s with turns, upright or lying, and an upright zombie walked
straight at where they ended, 400 times each. How often it did *not* get within 1.5 m, without a path search:

| Ground | player upright | lying, 1.5 m of room | lying, 0.6 m of room |
|---|---|---|---|
| calm / rough, natural | 19 / 10 | 19 / 11 | 19 / 10 |
| calm / rough, built on | 53 / 26 | 54 / 27 | 55 / 23 |
| random heights (3) | 21, 9, 14 | the same | the same |

Lying changes nothing there: what stops the zombie stops it for both. **Under things it does**: a gap one metre high
takes a box of 0.6 m and not a zombie of 1.48 m. Two metres into such a gap, a player would be out of every zombie's
reach for good.

So the rule is content's: **`prone.height` is at least the height of every kind that hunts and can't lie down
itself.** Load refuses less. The slice ships 1.5 m: eyes, hits and sight are the lying body's, and one fits only where
a zombie fits. The last step gives zombies `prone` as well and lowers it to 0.6 m. By D-PEN2IMC2LDAPWBO2 they use the
same step, and crawl faster than a player.

Beaten: a longer reach (hits through roofs), and bashing what is over the player (stone holds for ever). A zombie is
0.05 m wider to each side than a player; that gap is there today, upright.

## 6. The pose

| | There | Missing |
|---|---|---|
| player | `prone`, one still pose (skelly-assets, `doll.locomotion`): eye 0.29 m high, hands 0.25 m ahead of it, feet some 1.7 m behind | a crawl; lying down; getting up; legs drawn up; a blow from the ground |
| zombie | none lying | a crawl, a lying pose, reaching from the ground |

Neither skelly-assets nor the two free libraries it draws on (UAL1, UAL2) has a crawl. UAL2 has `LayToIdle`, a getting
up; I haven't looked at it.

Until the art is there, the body glides in its pose and the change is a blend from standing to `prone`, over the
crouch pose for getting up. A glide has read badly before, so the crawl is the first art to make, by whoever makes the
zombie's.

Drawing: the composer (`core/src/actors/compose.rs`) gets a `prone` weight like the one for `airborne`. Pitch and roll
turn the root about the point under the eye, so the renderer stays as it is. The culling box in
`table.rs#pose_actor_with` starts at the feet and must go lower, or a body whose legs lie downhill vanishes at the
picture's edge.

## 7. Values

An optional part of the habitus, `prone`, like `climbing`: a kind without it can't lie.

| Value | Player | Zombie (step 7) | Refused |
|---|---|---|---|
| `height` | 1.5 m, then 0.6 m | 0.6 m | under `step_height`; over the standing height; under a hunter's that can't lie; on a voxel seam (`off_the_seams`) |
| `eye_height` | 0.29 m | from its pose | 0.25 m or less; over `height`; more than 1 cm off the pose |
| `speed` | 0.8 m/s | 1.2 m/s | 0; over `walk_speed` |
| `acceleration` | 10 m/s² | 10 m/s² | as `ground_acceleration` |
| `down_s`, `up_s` | 0.5 s, 1.0 s | 0.5 s, 1.0 s | 0; over 4 s (more than 127 ticks) |

1.5 m passes `off_the_seams`, which refuses whole voxels and two skins, 1.502 m or so. A model without a lying pose is
refused for a kind with `prone`.

## 8. What it costs

The worst siege stands at 7.5 to 7.8 of 8 ms, so nothing may be added for each hunter.

| For each | upright | lying |
|---|---|---|
| hunter that looks | up to 16 to 20 voxels, a ray for those lit enough | up to 10: less |
| hunter that walks | own box | the same (step 7: the same step, a lower box) |
| hunter that strikes (harm's, not built) | one ray | the same |
| lying player, a tick | – | one lie: 8 to 10 sweeps, about one more step of a walker; eight players are eight steps beside 256 |
| target's light | one flood | one flood, from a box of up to 125 voxels against 20 |

The lie is kept with the place, the yaw and the world's revision, so a body at rest costs nothing. The light is what I
can't reckon; the bench has it as a stage.

**`prone::bench`** (`server/tests/world/prone.rs`, on `support/world/pursuit.rs`), a server of its own:

- Rough natural ground, four sites 200 m apart, two players and 64 hunters at each: eight crawlers, 256 hunters. Sites
  are chosen so that all 256 see prey, as the siege's are.
- Two phases of 3,000 ticks after 300 to settle, on the same tracks at the same 0.8 m/s: **upright**, then **lying**.
  A turn every 2 s. In the lying phase each player gets up and lies down again every 20 s, two at a time. Every player
  carries a light.
- Players take no harm, so that the hunt goes on; hunters stand at them, and strike once harm has brought that.

It fails if, in the lying phase,

1. the tick's p99 is over 8 ms;
2. its p99 is more than 0.4 ms over the upright phase's, so that a fault is found though the budget still holds;
3. fewer than 200 hunters hunt on average (else it measured an empty field);
4. players lie, settled, in fewer than 85 % of the player-ticks, or make less than 60 % of the way asked;
5. any client replays with a difference on a clean link.

It reports the stages (sensing, light, step), voxels and rays a look, and sweeps a lie. The siege of record is run
once before and after steps 6 and 7.

## 9. For the owner

1. **May lying take a player where a zombie can't stand, once zombies can crawl in after them?** I recommend yes. With
   it, one crawls under a floor or through a low hole, and what follows crawls too. Without it, lying only makes one
   small and hard to see. The slice is whole either way, up to step 6.
2. **May it come first with a body that glides in a still pose?** I recommend yes, for play among ourselves, and that
   the crawl is made before others play it. No: the key (step 3) waits until there is a crawl.
3. **May one build while lying, but not strike?** I recommend so. Yes to both means blows nobody sees coming, until
   there is a clip.

## Where it meets others' work

| With | What |
|---|---|
| harm | the action's third bit (its push-off stays value 3) and one free bit for aiming; the climb byte's top bit is taken here, so harm's idle bits must be others; the lying hit volume in place of a box 0.5 m high; `lie()` for somebody down or dead (poses `downed`, `dead` are there); a grip on somebody lying: may they get up? (I'd say the grip holds them down); wounded pace times `prone.speed`; the notice line |
| moving zombie | crawl, lying pose and reach from the ground, for step 7; a gait that follows the way drawn, for the player's crawl too |
| air and sun, light | eyes and lamp at 0.29 m: long flat light over the ground, more of it in the picture, against a night budget that is tight; `LitActor`'s mask; a body on dark ground is never drawn darker than the sim judges it |
| base on facets | nothing waits for it; the reader for blocks goes with the old ground |
