# Plan: a player lies down

2026-12-31. The design is `DESIGN.md`; "section n" is a section of it. Each step builds, passes the gate and can merge
alone.

Two things differ from the milestone's order (flat, slope, crawl, hit and zombie). The crawl's *speed* is in the step
from the start, as the walk takes a speed anyway and forbidding it would be code to throw away; step 5 is what makes
it a crawl that holds. And steps 1 and 2 come before anything is seen, because box, eyes, wire and save must be right
on the day the key exists.

## Steps

### 1. Box and eyes are asked by state
Nothing changes in play.
- **Files**: `core/src/content/habitus.rs` (`posed`, `eye_height`), `core/src/movement.rs`, `core/src/predict.rs`,
  `core/src/build.rs`, `core/src/replica/lights.rs`, `core/src/world/light.rs`, `server/src/sim.rs`,
  `capi/src/{actors,remotes}.rs`, `client/src/{window_main,camera}.c`: the table in section 1.
- **Tests**: the ones there are. New: the eye height that the C API gives for a standing own player is the habitus's;
  fails if a caller reads another state.
- **Must not change**: any figure of the step's replays and of the siege; no byte on the wire.

### 2. The stance in the step, the input, the wire and the save
No shipped kind has `prone` yet; the test pack's player does.
- **Files**: `core/src/content/habitus.rs` (`ProneContent`, `MorkProne`, `validate`, `feed_tunable`),
  `core/src/content/actors.rs` (the hunters' rule, section 5), `core/src/movement.rs` (`Prone = 4`,
  `ActorState.changing`, `Action::{LieDown, GetUp}`), new `core/src/movement/prone.rs` (enter, change, leave),
  `core/src/movement/facets/{mod,questions,step}.rs`, `core/src/build.rs` (strikes, and builds while changing,
  refused), `core/src/protocol.rs`, `core/src/predict.rs`, `core/src/held.rs`,
  `server/src/{sim,actors,characters,devtools,told}.rs`, `server/src/storage/codec.rs` (`FORMAT` 7),
  `capi/src/{ffi,walking,state}.rs`, `content/packs/mork.test.ts`.
- **Tests**, each on both grounds where it moves:
  - *the table of section 2, a case a row*; fails if a change ends early, a second wish turns it back, or a fall or
    slide ends the mode;
  - *under a roof of 1.5 m one lies, crawls and can't get up; a step further one can*; fails if the low box is not
    used, or room is asked against it;
  - *turned back halfway up, under a roof that was built meanwhile*; fails if a change needs a second test;
  - *a low box crawls up single blocks* (the trial's stairs); fails if the step height is cut with the height;
  - *10,000 random inputs with the two actions, replayed from every acknowledged state, end where the server does*;
    fails if `changing` is lost in the header;
  - *wire*: every mode and incarnation there and back, the climb byte with 1 to 127 ticks, unnamed values refused, the
    record 36 bytes, a full header in its budget;
  - *save*: left lying under a low roof, back in the same place, lying; left halfway, back standing; a mob saved lying
    whose kind can't, refused;
  - *content*: one refusal for each cell "refused" in section 7, and a hunter taller than `prone.height`.
- **Must not change**: climbing and flight tests; `MorkMovementMode`'s numbers so far.

### 3. Flat ground: the key, the eyes, the pose
The first step one can play. The shipped player gets `prone` with 1.5 m.
- **Files**: `client/src/walk.{c,h}` (a level and a hold on one row), `client/src/walk_test.c`,
  `client/src/window_main.c`, `core/src/actors/{compose,doll,rigs,manifest,table}.rs` (the `prone` weight, the pose's
  eye), `capi/src/remotes.rs`, `content/packs/mork.body.ts`, `content/local/en.ts` and the notice line, the client
  manual.
- **Tests**:
  - *`walk_test`: C held lies down once, held again gets up once, a tap sends nothing, in flight C is the descend
    level and no action*;
  - *the posed eye stays on the camera's vertical, within 1 cm, on every tick of both changes*
    (`core/tests/first_person.rs`); fails if eye and pose move at different speeds;
  - *a second player's drawn bones equal the own ones for the same state* (`capi/src/remotes/tests.rs`);
  - *nothing of the own body is nearer than the clearance, looking all round while lying*;
  - *a refused `GetUp` shows the notice, a lying down refused does not*.
- **Shown**: a picture from the side, from above and in first person, flat, for the owner.
- **Must not change**: the walking, climbing and airborne poses (the composer's fixtures).

### 4. Along the ground
- **Files**: new `core/src/movement/lie.rs` with its readers for facets and blocks,
  `core/src/actors/{compose,table}.rs` (root's turn, culling box), `capi/src/remotes.rs` (easing).
- **Tests**:
  - *planes of 0, 10, 20, 30 and 45 degrees, eight headings: pitch and roll within 1 degree of the plane's*;
  - *a ridge, a gully, a ledge, a block's step up behind and in front, a wall 0.6 m behind: the numbers written out*;
    the wall fails if `length` isn't cut;
  - *no sampled ground stands over the line by more than 5 cm, on the rough patches*; fails on a wrong first height,
    as the trial had it at first;
  - *server and client reckon the same bits from the same state*;
  - *the drawn bones lie inside the culling box on 45 degrees, head uphill and downhill*.
- **Shown**: the picture again, on 20 and 40 degrees, over a ridge, on stairs. **The owner's acceptance is of this
  one.**
- **Must not change**: where a player stands or goes: movement never reads `lie`.

### 5. Crawling that holds
- **Files**: `core/src/movement/facets/` and `core/src/movement/` tests, `server/tests/world/prone.rs` (new),
  `core/src/actors/compose.rs` (the crawl's gait once there is a clip, by the way drawn), content.
- **Tests**:
  - *the trial's crawls as a test, 200 on each patch: the lying make at least 95 % of the way the upright make at that
    speed*; fails on a box that catches;
  - *eight clients crawl rough ground, lie down and get up, over a link with loss and 150 ms: no difference after the
    replay, none beyond the walk's own tolerance in what is drawn*;
  - *an edit takes the ground away under one who lies, and puts a block on the way of one who is getting up*.
- **Must not change**: `facet_step`'s sweeps for the upright.

### 6. What a hit and a zombie make of it
- **Files**: `core/src/movement/lie.rs` (the hit volume, the ten voxels), `core/src/world/{light,perception,cone}.rs`
  (`Body`'s mask), `core/src/replica/lights.rs`, `server/src/sim.rs` (`perceive_targets`, `compute_body_light_into`),
  `server/tests/world/prone.rs` (`bench`).
- **Tests**:
  - *every drawn bone's middle lies in the hit volume, and the volume is nowhere more than 0.15 m from a bone*, over
    the pictures' grounds; fails if pose and volume part;
  - *seen on open lit ground from 10 m at every height of the ground within a voxel*; fails if a sample falls into a
    solid voxel;
  - *behind a block 0.5 m high not seen lying, seen standing; in one voxel of light, seen by that voxel*;
  - *client and server light the same voxels*;
  - *a zombie sent at whoever lies comes within its reach wherever it does for one who stands there* (the trial's
    `hunters_come`), at the shipped height;
  - `mise run deploy U-X5CO5VDSNGVO5WH5 world --ignored --exact prone::bench` (the name as the harness gives it), and
    the siege of record before and after.
- **Must not change**: verdicts on the upright: the sight and light tests stand as they are.
- **Harm** takes the volume when it builds its blows. If harm is there first, its box 0.5 m high is replaced here.

### 7. Under things, with zombies after you
Only on the owner's yes to question 1, and with the zombie's crawl and lying pose there. Without it the slice ends at
6.
- **Files**: `content/packs/mork.body.ts` and the zombie's kind (`prone`; the player's 0.6 m),
  `server/src/sim/states.rs` (lies down when the low box fits ahead and the standing one doesn't, gets up when it fits
  for 1 s), `server/src/nav/class.rs` (a class for the lying box), `server/src/spacing/door.rs`,
  `server/src/storage/codec.rs`.
- **Tests**:
  - *a player 3 m into a gap one metre high is reached, on both grounds, and so round a corner in it*; fails if only
    the step crawls and the search doesn't;
  - *a herd at the gap goes in one after another, and none stays lying outside it*;
  - *the content rule lets 0.6 m in only because the zombie has `prone`*: take it away and load refuses;
  - `prone::bench` and the siege of record again. A second nav class is this step's risk: count its cells before
    building the rest.

## Order and size
1 to 6 one after another; 4 can start beside 3. The largest is 2. 7 is planned anew when 6 is in, since the ground of
blocks may be gone by then.
