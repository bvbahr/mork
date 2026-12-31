# Plan: a player lies down

The design is `DESIGN.md`; "section n" is a section of it. Four steps, one after another; the first is on main. Each
builds, passes the gate and merges alone, and after the first three the shipped game is what it was: no shipped kind
has `prone`, so the key does nothing.

**The tests' content, the same for both peers.** Step 1 adds the set `content/sets/test-prone.content.ts`: `test-doll`
(the test world, its player drawn as the shipped doll, which has the pose) with the player's `lying` and `prone` added.
`scripts/content.sh` compiles it with the others. It is loaded and announced as the shipped one is:

| Test | How it gets the set |
|---|---|
| a scenario of server and scripted clients | `support::choose_content("test-prone")` first, as `server/tests/night.rs` does with its own; server and clients then load it by `SharedContent::load`, and the client holds it against the announcement |
| a server of it beside another content | `support::start_server_of("test-prone", …)` |
| the C API | `SharedContent::load(&compiled("test-prone"))` into `StubServer::serving` (`capi/tests/c_api.rs`) |

No helper is to be written. `laying_desk` isn't one of these: it changes the server's own content alone. The faceted
ground has hand-made scenes in the core's tests; a scenario on it gets a second set, `new-ground` with the same two
parts.

## 1. The stance: step, input, wire, prediction, eyes

- **Files, the step**: `core/src/content/habitus.rs` (`lying.eye_height`, `prone`, their checks but for the pose),
  `core/src/movement.rs` (three modes, `changing`, two actions, `eye_height`, `stepping_mode`, `step`, `walking`), new
  `core/src/movement/prone.rs` (the stance code), `core/src/movement/facets/questions.rs` (`stepping_mode`, `bears`),
  `core/src/movement/facets/step.rs` (`step_actor_gathering`, `Aim::of`), `server/src/sim/reduced.rs` (its match on the
  mode).
- **Files, the rest**: `core/src/protocol.rs`, `core/src/{build,held}.rs`, `server/src/{sim,pilot,devtools}.rs`,
  `server/src/storage/codec.rs` (`read_mob`), `core/src/predict.rs` (`compare`, `aim`), `capi/src/ffi.rs`, the new set.
- **Who takes `eye_height(habitus, state)`** (read): `core/src/build.rs` (`aim_from`, `aim_faceted`, an edit's check);
  `core/src/predict.rs#aim` and `core/src/predict/view.rs` (the shown state, or the server's while fenced);
  `capi/src/state.rs` (the aim and its fallback); `core/src/replica/lights.rs#LitActor::of`; `server/src/sim.rs`
  (`build`, `perceive_targets`, the actors' light); `capi/src/{actors,remotes}.rs`; `client/src/{window_main,camera}.c`,
  which are given the height.
- **Who asks for `Walk` and means "on foot"** takes the three too, by one question on the mode: `capi/src/remotes.rs`
  (`airborne`, a carry's `through`, and wherever a told mode is held against `Walk`), else others who lie are carried
  straight through hills. A jump, a grab and the marks of `predict/evidence.rs` go on asking for `Walk` alone.
- **Tests**, on both grounds where it moves:
  - *a case for each row of "What happens" in section 1*; fails if a second wish turns a change round, or a fall ends
    the mode;
  - *in each of the three modes every action but the two comes out of the stance code as it went in*; the match on the
    action has no "everything else" arm, so harm's push-off can't be added without being decided here;
  - *a runner lies down: the speed falls by `prone.acceleration` a tick, and never at once*; fails with a lowered reach;
  - *turned back on every tick of both changes: the eyes never move by more than a tick's share*; fails on a rounding
    that jumps or ends early;
  - *a kind with `lying` and no `prone`, set to `Prone`: stays, doesn't move, and `GetUp` does nothing*;
  - *replay from acknowledgements that went through the encoder and decoder, late, twice, lost, with a stall, and with
    a placement in between: mode, `changing` and place are the server's on every tick, the pitch within 0.18°, and no
    `state_corrections` are counted*;
  - *the wire*: every mode and incarnation there and back; **1 to 127 ticks with every short pitch there and back, in
    both changing modes; 0 ticks and the pitch −256 refused there; both ends of the pitch are straight up and down**;
    every other mode's pitch bit for bit as before; the record 36 bytes, a full part 0 still 30 of them;
  - *two decoded records of the same mode, between them a reversal down, up, down, and in another run a stall: from the
    second on, mode and ticks left are the server's, also for a client that sees the player first there*;
  - *lying, the aim starts 0.29 m over the feet, also from the server's word while fenced, and server and client judge
    the same edit alike*; fails where a caller still reads the habitus;
  - *lying one builds; in a change a build, and in all three a strike, is denied with the new reason in `Denied`
    (`core/src/build.rs`), by the server and in the prediction*;
  - *a crawl makes no noise, building while lying does, and a runner who lies down is heard on each tick as fast as a
    step and on none slower*;
  - *join, lie down, leave, join, then neutral ticks: stands*; *a mob saved in one of the three is refused*;
  - *each cell "Refused" in section 5 but the pose's and the boxes', at 30 and at 128 ticks a second*;
  - *a place one can't stand in is not entered lying, and a block one can climb standing is climbed lying*.
- **Must not change**: walking, climbing and flight replays bit for bit; the numbers of the modes there are; the sweeps
  of a step.

## 2. No legs in walls: the four pieces, the turn, the way

`WALLS.md` is its design; section 7 there has the files, the tests and what is given up first. The body's measures are
an argument from the start. Beside those tests:

- *planes of 0, 10, 20, 30, 45 and 50 degrees at eight headings, each rising along an axis and along the diagonal: the
  body's plane is on the ground under the eye to 2 cm, its roll is right to 1 degree, and its pitch never under the
  ground's and over it by no more than `WALLS.md` says*; fails on the wrong sign, and where the pivot isn't brought down
  from the uphill corner;
- *a ridge, a gully, a ledge, a block before and behind, a wall 0.6 m behind, no ground at all: numbers written out*.
- **Before the merge** the worst siege runs on the reference machine with eight players at walls, and with eight who flick
  round on strewn ground on every tick. If that misses 8 ms, `WALLS.md` says what goes first.
- **Must not change**: a step, a turn and an edit of anybody who doesn't lie.

## 3. The one body: pose, hits, sight, light

- **Files**: `core/src/movement/lie.rs` (the six boxes, the ten points and how each learns its ground),
  `core/src/content/{habitus,actors}.rs` (`lying`'s boxes; **`up_s` moves from `prone` to `lying`**, for a kind that can
  only be helped up, 127 ticks at most, as a rise that health starts is told before its first tick is counted; with `Changes::of`, the loader's checks, the content's identity and the C side),
  `core/src/actors/{compose,doll,rigs,manifest,table}.rs` (the pose, and the lying eye held to it within 1 cm,
  D-2A5WZM4ZFZPHHUAU), `capi/src/remotes.rs` (others' changes), `core/src/world/{light,perception,cone}.rs`,
  `core/src/replica/lights.rs`, `server/src/sim.rs`, the sets.
- **The boxes**, for a tilt of 15, 30, 50, 70 and 90 degrees (lying); straight between, and as at 15 below it. From
  `prone_boxes.py` on `trial/prone-body`. In metres from the eye; the arms' "across" is mirrored for the other one:

| Box | along, behind the eye | in front of the eye, lying: under it | across |
|---|---|---|---|
| head | from −.13 −.13 −.13 −.12 −.10, to .24 .26 .28 .28 .27 | from −.24 −.25 −.26 −.25 −.23, to .06 .08 .11 .13 .16 | ±.11 |
| trunk and legs | from .20 .21 .22 .22 .21, to 1.74 1.76 1.76 1.75 1.73 | from −.35 −.28 −.19 −.12 −.05, to .07 .10 .15 .20 .31 | ±.28 |
| upper arm | from .22 .22 .22 .05 −.07, to .61 .57 .40 .38 .35 | from −.23 −.19 −.10 −.08 −.04, to .07 .22 .31 .33 .28 | from .11 .10 .07 .06 .06, to .34 |
| forearm and hand | from .45 .38 .05 −.32 −.51, to .92 .69 .39 .24 .09 | from −.11 .04 .15 .15 .06, to .35 .63 .73 .54 .24 | from .16 .14 .10 .08 .08, to .38 .37 .35 .34 .33 |

- **Tests**:
  - *on the planes of step 2 the eye is over the ground by what section 2 says*;
  - *the same state on the same ground gives the same body, whatever came before*: over an edge and back, first seen
    after a change of height, with lost records in between, from decoded words;
  - *hit*: from standing, the vertices of the drawn doll lie in the six boxes on every tick of both changes and lying,
    through a turn, at a wall, over a gully. With a gait running in, they may be outside in the first quarter of the way
    down and the last quarter up, by no more than 0.45 m. Rays at drawn hands, head and feet hit;
  - *missed*: over a grid of rays from the side, from above, from the front and along the body, each that passes every
    drawn bone's box by more than **0.22 m lying or 0.30 m in a change** misses, on every tick. And by name, lying: down
    between the forearms 0.3 m ahead of the eye, 0.36 m beside the chest, 0.12 m above the shins; half way through a
    change: between the forearms before the chest. Fails with one box for both arms;
  - *a kind with other measures and no `prone` is laid by its own*;
  - *the posed eye is within 1.5 cm of the state's on every tick of both changes* (`core/tests/first_person.rs`); *a
    kind whose pose is missing, whose lying eye is over 1 cm off it, or whose boxes are inside out is refused*;
  - *seen on open lit ground at every height of the ground within a voxel; not seen behind a block 0.5 m high; a point
    in a wall one block high gives nothing, nor does one deep in the ground in a change uphill; seen through the test
    world's glass, which is solid and not opaque*;
  - *a lamp carried while lying stays told, across the seams between voxels and on slopes*; fails if the lit box leaves
    the eye's voxel out;
  - *looks at a lying target go over ten voxels at most, and the list is made once a tick*: counted, not timed;
  - *the real hunt comes as near to whoever lies as to one who stands there*, on both grounds, on a few chosen places.
- **Must not change**: what is seen and lit of the upright; the poses there are (the composer's fixtures).
- **Shown**, from the tests' content: pictures from the side, from above and in first person, flat, on 20 and 40
  degrees, on stairs and at a wall, and a clip of crawling over an edge, where the body turns at once. **The owner
  accepts the pose here**, and step 4 waits for that.
- **Harm** takes the boxes from here. If it is in first, its own lying box goes in this step.

## 4. It ships: the key, the camera, the player's `prone`, the bench

- **Files**: `client/src/walk.{c,h}`, `client/src/walk_test.c`, `client/src/window_main.c`, `client/src/camera.c` and
  `capi/src/remotes.rs` (the step lag's cut), `content/packs/mork.body.ts`, `server/tests/world/prone.rs`,
  `server/tests/servers.txt`, `server/src/stats.rs` (the counters), the client's manual.
- **Tests**:
  - *C held lies down once and held again gets up once; a tap sends nothing; in flight C only descends; a C held while
    flight begins or ends does nothing until it is let go*;
  - *crawling up a flight of blocks, and changing on it, the camera is never under the ground nor nearer than the
    clearance to the own body*; fails if the step lag isn't cut;
  - *a second client sees lying down, crawling and getting up, in a phase of a shared scenario*;
  - *the shipped player's eye fits the pose*, as for standing;
  - *the bench's guards*, on counts written out: one of the eight at 59 % of its way, 199 hunters on average, or a
    second without a lit look at somebody lying voids the run, and eight players who change in turn don't;
  - `mise run deploy U-X5CO5VDSNGVO5WH5 world --ignored --exact prone::bench` (the name as the harness gives it), and
    the siege of record before and after.
- **Must not change**: the keys there are, a tap of C, the siege's figures.

Step 3 is the largest. If it must be cut, the pose goes first and hits, sight and light second. That is honest too, as
nothing is shipped before step 4.
