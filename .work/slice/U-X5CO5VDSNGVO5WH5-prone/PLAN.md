# Plan: a player lies down

The design is `DESIGN.md`; "section n" is a section of it. Three steps, one after another. Each builds, passes the gate
and merges alone, and after the first two the shipped game is what it was: no shipped kind has `prone`, so the key does
nothing. Tests get it from a helper in the test support that gives the *shipped* player `prone` in memory, as
`laying_desk` changes its content; that one is a doll with the pose, so it passes every check of the loader.
`content/packs/mork.test.ts` stays as it is.

## 1. The stance: step, input, wire, prediction, eyes

- **Files**: `core/src/content/habitus.rs` (`prone`, its checks), `core/src/movement.rs` (three modes, `changing`, two
  actions, `eye_height`, `stepping_mode`), new `core/src/movement/prone.rs`, `core/src/protocol.rs`,
  `core/src/{build,held}.rs`, `core/src/predict.rs`, `core/src/predict/view.rs`, `core/src/replica/lights.rs`,
  `server/src/{sim,pilot,devtools}.rs`, `server/src/storage/codec.rs` (`read_mob`), `capi/src/{ffi,state,walking,
  actors,remotes}.rs`, `client/src/{window_main,camera}.c` (they are given the eye height).
- **Tests**, on both grounds where it moves:
  - *a case for each row of "What happens" in section 1*; fails if a second wish turns a change round, or a fall ends
    the mode;
  - *turned back on every tick of both changes: the eyes never move by more than a tick's share*; fails on a rounding
    that jumps or ends early;
  - *replay from acknowledgements that went through the encoder and decoder, late, twice, lost, with a stall, and with
    a placement in between: mode, `changing` and place are the server's on every tick*; fails if the header drops the
    ticks;
  - *the wire*: every mode and incarnation there and back; the climb byte with 1 to 127; 0 and 128 ticks, a grab or a
    ladder beside a change refused; the record 36 bytes;
  - *lying, the aim starts 0.29 m over the feet, also from the server's word while fenced, and server and client judge
    the same edit alike*; fails where a caller still reads the habitus;
  - *join, lie down, leave, join, then neutral ticks: stands*; *a mob saved in one of the three is refused*;
  - *each cell "Refused" in section 5, at 30 and at 128 ticks a second*;
  - *a place one can't stand in is not entered lying, and a block one can climb standing is climbed lying*.
- **Must not change**: walking, climbing and flight replays bit for bit; the numbers of the modes there are; the sweeps
  of a step.

## 2. The one body: ground, pose, hits, sight, light

- **Files**: new `core/src/movement/lie.rs` (the slope, its easing, the three boxes, the ten points),
  `core/src/actors/{compose,doll,rigs,manifest,table}.rs`, `capi/src/remotes.rs` (others' changes, the easing),
  `core/src/world/{light,perception,cone}.rs`, `core/src/replica/lights.rs`, `server/src/sim.rs`.
- **Tests**:
  - *planes of 0, 10, 20, 30 and 45 degrees at eight headings: pitch and roll within 1 degree, the pivot on the plane,
    the eye over it by what section 2 says*; fails on the wrong reference point or sign;
  - *a ridge, a gully, a ledge, a block before and behind, a wall 0.6 m behind, no ground at all: numbers written out*;
  - *the vertices of the drawn doll lie in the three boxes, on every tick of both changes, from standing, walking and
    running, through a turn, at a wall, over a gully*; fails if picture and boxes part. Rays at drawn hands, head and
    feet hit;
  - *a client that lost words and one that sees the player first in the middle of a change: apart by no more than, and
    no longer than, sections 1 and 2 say*, from decoded words;
  - *the posed eye is within 1.5 cm of the state's on every tick of both changes* (`core/tests/first_person.rs`);
  - *seen on open lit ground at every height of the ground within a voxel; not seen behind a block 0.5 m high; a point
    in a wall gives nothing*;
  - *a lamp carried while lying stays told, across the seams between voxels and on slopes*; fails if the lit box leaves
    the eye's voxel out;
  - *looks at a lying target go over ten voxels at most, and the list is made once a tick*: counted, not timed;
  - *the real hunt comes as near to whoever lies as to one who stands there*, on both grounds, on a few chosen places.
- **Must not change**: what is seen and lit of the upright; the poses there are (the composer's fixtures).
- **Shown**, from the test's content: pictures from the side, from above and in first person, flat, on 20 and 40
  degrees, on stairs and at a wall. **The owner accepts the pose here**, and step 3 waits for that.
- **Harm** takes the boxes from here. If it is in first, its own lying box goes in this step.

## 3. It ships: the key, the camera, the player's `prone`, the bench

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
  - `mise run deploy U-X5CO5VDSNGVO5WH5 world --ignored --exact prone::bench` (the name as the harness gives it), and
    the siege of record before and after.
- **Must not change**: the keys there are, a tap of C, the siege's figures.

Step 2 is the largest. If it must be cut, ground and pose go first and hits, sight and light second. That is honest too,
as nothing is shipped before step 3.
