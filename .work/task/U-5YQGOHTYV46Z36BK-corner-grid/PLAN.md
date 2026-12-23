# Plan: task/corner-grid, carried light packed 4 bits a level in 2x2x2 blocks

I ran no build, test or measurement. "Read" means I verified it in the source, "worked out" means derived from what I read, and "assumed" means not checked. Line numbers are that tree's and will move once lit-draw is in. When I looked, 94c0d4a5 was not yet in main.

## 0. What matters most

- The probe's claim holds for every fine terrain face, including slopes, interiors and ladders. **It does not hold for actors.** They read 2x2x2 voxels at any parity, so they touch 1 to 8 blocks and keep their eight reads.
- A light falls from 28,276 to 17,388 bytes on the GPU, and from 28,288 to 17,408 a buffer in the session block.
- Layout, API constants and shaders must switch in one commit. One preparatory commit goes before it.
- The speed is unknown, so measure right after the switch commit, before the review round.
- Lights already merge on the CPU, and the noted 6.21 to 6.85 ms on walkers was measured with merging in. By my working, walkers' seven glowsticks draw as about two grids: level 8, 4 voxels apart, at most four to a grid.

## 1. Layout

### Session block and GPU bytes
All worked out from `core/src/world/light.rs:511-547`.

- **Block:** one little-endian `u32` holds 2x2x2 voxels, 4 bits each. Levels are 0 to 15, so they fit. Blocks start at the world's even voxels, not at the grid's corner.
- **Size:** 29 consecutive voxels always meet exactly 15 blocks. That is 15³ = 3,375 words, or 13,500 bytes.
- **Padding:** the blocks cover 30 voxels an axis, so there is one spare layer an axis.
  - It is on the low side when the corner's coordinate is odd, and on the high side when it is even.
  - Its nibbles are written 0. A bounds check by block then gives today's "0 outside the grid".
- **First block:** `corner.div_euclid(2)` on each axis, which is `pooled_corner(corner, 2)`.
- **Word order:** `bx + 15 * (bz + 15 * by)`, the same as pooled copy 1.
- **Nibble order:** x, then z, then y, as elsewhere in the code. The shift is `(x&1)<<2 | (z&1)<<3 | (y&1)<<4`. The probe used x, y, z; only the order differs.
- **By bytes:** byte `4*block + (z&1) + 2*(y&1)`, low nibble for even x.
- **Pooled copies:** unchanged, one byte a cell. Copy 1 is at 13,500 (3,375 bytes) and copy 2 at 16,875 (512 bytes), ending at 17,387. One zero byte pads to 17,388, because `client/src/carried.c:6` needs whole words.

| | Today | Packed | Change |
|---|---|---|---|
| Light on the GPU, and copied per upload | 28,276 | 17,388 | -10,888 |
| Session buffer (64-byte aligned) | 28,288 | 17,408 | -10,880 |
| Session block, 31 slots x 3 buffers | 2,630,784 | 1,618,944 | -1,011,840 |
| GPU, storage and staging, 31 slots each | 1,753,112 | 1,078,056 | -675,056 |

### Why four reads cover the nine voxels
- Three consecutive voxels on an axis always meet exactly two blocks: {b, b+1},{b+2} from an even start, {b},{b+1, b+2} from an odd one.
- The nine voxels span three along `ua`, three along `va` and one along the face's axis, so 2x2x1 blocks. The face's sign only moves the layer.

Checked against the shader's reads (`client/src/terrain.c:325-420`):

| Case | Reads | Four suffice? |
|---|---|---|
| Fine faces on x, y or z, either sign | 3x3 in one layer | Yes |
| Slopes on the lattice | Same branch, axis 1 | Yes |
| Interiors | `r = held_inside(p, v_block)`, then 3x3 in that voxel's layer | Yes |
| Ladders | Same branch | Yes |
| Grid edge | Outside blocks and padding both give 0 | Yes |
| Coarse faces | Pooled bytes, 2 to 8 reads | Unchanged |
| Actors (`client/src/actors_render.c:44-56`) | 2x2x2 at any parity | **No** |

`carried_at` is relative to the camera's chunk. Its parity equals the world's because `carried.c` asserts that a chunk's edge is a multiple of 4 (read).

### Terrain shader
Outside the light loop, once a fragment:
- `v0 = square - du - dv`, `low = v0 >> 1`, `pu = v0[ua] & 1`, `pv = v0[va] & 1`.
- Four shifts, for `v0`, `v0+du`, `v0+dv` and `v0+du+dv`: call them s00, s10, s01, s11.

For each light, `at = low - (corner >> 1)`, then four `carried_block` reads w00, w10, w01, w11 at `at`, `+du`, `+dv`, `+du+dv`. Each gives 0 outside. Then:
- `m0, m2, m6, m8` come from w00, w10, w01, w11 at s00.
- `m1` is from `pu ? w10 : w00` and `m7` from `pu ? w11 : w01`, both at s10.
- `m3` is from `pv ? w01 : w00` and `m5` from `pv ? w11 : w10`, both at s01.
- `m4` picks by both, at s11.

Leave the `c00..c11` and `mix` lines as they are, except that `m[k]` becomes plain variables. Avoid an array indexed at run time.

### Actor shader
Keep `from`, `q`, `b`, `f` and the mixes untouched, so the floats stay the same. Only the fetch changes. With `v = b + offset + carried_at[i].xyz`, it reads block `(v >> 1) - (carried_at[i].xyz >> 1)` and takes the nibble by `v & 1`.

## 2. Where the packing is done

- **Packing:** in `ActorBox::carried` (`light.rs:873-900`), on the worker, called from `core/src/workers.rs:470-495`. It writes from the flood straight into the unpublished session buffer, with no scratch and no allocation.
- **Pooling:** `pool` (`light.rs:902-925`) reads the packed words. Copy 1 is each word's largest nibble, and copy 2 the largest of copy 1's cells.
- **Merging:** stays on the API thread (`core/src/replica/lights.rs:213-235, 577-592`).
  - All grids share the world's blocks, so offsets are whole blocks.
  - Each byte becomes `(a&15).max(b&15) | (a&0xf0).max(b&0xf0)`, over 13,500 bytes where it was 24,389.
  - `Lit::with` already ensures voxels outside the merged grid are dark, so its padding stays 0.
- **Cost:** I expect a small change either way (assumed). `light_job_cost` (`core/src/replica.rs`, ignored) and the `light-job` and pump timings settle it.
- **Declared and counted:** `LIGHT_BUFFER_BYTES` follows `CARRIED_LIGHT_BYTES` (`core/src/session.rs:110`), and `client/src/carried.c:15-16` follows the C constant. No new capacity is needed.

## 3. Steps

Build on a new branch off main, after lit-draw merges.

**Commit 1: the oracle reads its own voxels (no layout change)**
- `light.rs`: split the flood out of `carried`, and add `carried_voxels(eye, level, out)`, which writes 24,389 plain bytes by `grid_index`.
- `core/src/replica/check.rs:211-226, 241, 385-405`: use it, with `grids` sized by `CARRIED_GRID_VOXELS`. The check run's block falls by 31 x 3,887 = 120,497 bytes.
- Why: the never-darker check stays independent of the packing it judges.
- Deletes: the oracle's unused pooled copies.

**Commit 2: the switch**
- `light.rs`: new constants, packed `carried`, `pool` from words, and an accessor `carried_level(bytes, corner, voxel)`.
- `replica/lights.rs`: `merge_grid` by blocks, and `merge_into`'s fill and slice lengths. Update the docs at `session.rs:12-15`.
- `capi/src/lights.rs:17-51, 66-68`: bytes 17,388, offsets 13,500 and 16,875, the doc, and the assertions.
- `client/src/carried.h:64-93`: add `carried_block` and a one-voxel read. `carried_cell` keeps only the pooled copies.
- `client/src/carried.c:97-122`: `carried_reach` takes the corner and walks nibbles. A voxel is `2*block + bit - (corner & 1)`. Its results stay the same.
- `client/src/terrain.c`: the fine branch and the comment at 268-275. `client/src/actors_render.c:44-56`: the fetch.
- Test copies in `core/src/world/mesh/tests.rs:532-757, 1713-1742`, `replica.rs:4078, 4855-4908`, and `server/tests/night.rs:477-480`, which reads raw bytes.
- Deletes: the byte grid, the voxelwise merge, the voxel-walking `pool`, the nine-read loop, and `carried_cell`'s grid case.

**Commit 3: evidence** in the unit's own `STATE.md`. The lead updates D-POPK6KKQKG2YHS3Z ("nine reads") on main and adds any new decision.

**Where lit-draw touches**
- Shared files are `actors_render.c`, `terrain.c`, `PILLARS.md` and `scripts/build.sh`. I expect only textual conflicts.
- It does not change `carried_at_point`, `CARRIED_GLSL`, `carried.{c,h}`, `light.rs` or the test copies (read).
- Its actor share is 3.77 of 4 ms, so the actor shader must not get slower.

## 4. Tests

**Existing tests that hold the levels, carried over**
- `light.rs`: `a_carried_light_lights_as_a_lamp...`, `a_wall_stops_a_carried_light...`, `each_pooled_copy_holds_the_brightest...`, `a_light_job_s_box_allocates_nothing...`.
- `mesh/tests.rs`: the never-darker, no-step, slope, ladder and actor tests, and `the_copies_stand_for_the_shaders_as_they_are_written`.
- `replica.rs`: `a_full_frame_lights_every_actor...` with `drawn_merged`, and `the_light_slots_allocate_nothing...`.

**New tests, and the change that must make each fail**
1. Packed levels equal `carried_voxels` at every voxel, over the generated `scenes()` (`mesh/tests.rs:81`), with odd, even and negative corners. Start the buffer at 0xee and require zero padding. *Fail by: swapping the y and z nibbles; not writing the padding.*
2. The terrain copy's nine levels equal the plain voxels', for all six faces, both parities, and up to 2 voxels outside the grid. Count exactly four block reads, and compare the blended level with `==`. *Fail by: dropping one block; ignoring an odd start.*
3. The actor copy's eight levels equal the plain voxels'. *Fail by: taking parity from the grid's corner instead of the world.*
4. A packed merge equals the voxelwise brightest, at odd and even offsets. *Fail by: an offset wrong by one block; a max over whole bytes.*
5. The reach from packed bytes equals a plain walk's, through the Rust copy `reach_of`. *Fail by: dropping the corner's parity.*

**How the two sides are tied (criterion 1)**
- Tests 1 to 3 share `carried_voxels` as their truth.
- The Rust copies are held to the GLSL and C text line by line, by `the_copies_stand_for_the_shaders...`. Extend it to `carried_block`, the nine picks and the new `carried_reach`.
- The PILLARS Agreements row for these files already covers the tie. Change its wording only if it names the old form.

**The roof edge by night (criterion 2)**
- Two separate runs cannot match, since actors move by frame time. Draw the same uploaded frame both ways instead, as lit-draw's rig did (f1db1858 on `task/lit-draw-rig`, "never merged").
- On a throwaway commit, the client unpacks each light into a second buffer in the old layout. It draws terrain and actors with the old shader text and then the new, saves both, and compares the bytes.
- Scene: a glowstick at the roof's edge at midnight, from the four earlier views (rim, close, along, top). I found no such set in `content/sets`, so the rig brings its own on walkers' roof (`content/sets/walkers.content.ts`).
- Add `glow`, `glow-cave`, a slope, merged walkers and coarse terrain, all on the reference machine.
- **Control:** alter one level by 1 and see the comparison report a difference.
- The rig proves the shaders only. The core's packing rests on tests 1 and 4.
- Then run `glow`, `glow-cave` and `glow-hand` for the never-darker check.

## 5. Measurement

- **Builds:** main with lit-draw in, against the branch on that same main. Each has its own worktree.
- **Runs:** `walkers` and `frame-players`, by `mise run deploy <unit> <run>`, one deploy at a time. Take five pairs of each in turn, swapping which goes first: 20 runs.
- **After each run:** copy the logs out, since the next deploy overwrites them. Compare held and meshed chunk counts.
- **Void runs:** `walkers` is an evidence run that does not wait for a quiet machine, so read its load stamp. Repeat a pair only for load, a failed gate or differing counts, never for its timing.
- **Noise:** one build's terrain p99 spreads about 1 ms between runs, and main's walkers spread 0.64 ms (6.21 to 6.85).

**Rule, fixed now, on medians of terrain's GPU p99**
- **Gain:** walkers' median falls by at least 0.6 ms, the branch is lower in at least 4 of 5 pairs, and frame-players' median is no more than 0.3 ms higher.
- **Harm:** either median rises by more than 0.3 ms, or a budget main holds is broken.
- **Anything else:** no gain shown. Do not add runs to change the answer.

Also check:
- `gpu-actors`, `light-job` and pump medians are no worse than main's own spread.
- `crowd-d256-night-near-lit` stays within its 4 ms, in two runs a side.

**If there is no gain or there is harm:** do not merge. Report the numbers and the memory saved (1.01 MB of session block, 0.68 MB on the GPU). The merge is then the owner's call.

## 6. Risks and questions

- **Speed:** fewer reads may be offset by shifts and selects, and overdraw may dominate. If the first pair is poor, one variant is worth trying: unpacking in a plain loop. Choose the form before the ten pairs start.
- **Exact pixels:** the compiler may fuse the blend differently, so equal levels could still differ in a float's last bit. If the rig shows such a pixel, report it; do not loosen the comparison.
- **Actors:** eight reads remain, with a little more integer work each. This is the likeliest regression.
- **String limits:** C promises only 4,095 bytes a literal, and `TERRAIN_SOURCE_CAPACITY` is 16,384. Check both.
- **Byte order:** bytes read as words assume little-endian, as today.
- **Unsure of:** whether any test pins a total memory figure that will move. I found no literal 28,276 or 28,288 outside `capi/src/lights.rs`.

**For the owner:** nothing blocks the build. The lead should tell the owner that criterion 1's "four words a light" is true of terrain's fine faces but not of actors, where it cannot hold. A question arises only if the measurement shows no gain or a pixel differs.
