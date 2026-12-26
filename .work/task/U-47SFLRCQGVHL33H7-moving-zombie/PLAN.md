# Plan — Step 3 ("The door")

Self-contained implementation plan for step 3 of `U-47SFLRCQGVHL33H7` (`task/moving-zombie`). Read `DESIGN.md` alongside this plan for the exact math, encodings, limits, and rules.

## Cut anew on 2026-12-25
The check of the review's fixes left faults open (`gpc21:/opt/coding/share/mork/moving-zombie/step3-fixes-check.md`), so step 3 as one piece stops. It is three steps now, each with its own review. Where this part and the commits below differ, this part holds.

| Step | What | Waits on |
|---|---|---|
| **3a. The reader** | commits 1 and 2, as mended below | nothing |
| **3a2. What a file may ask** | one table of limits and one ground fit, below | 3a |
| **3b. The zombie's file** | commits 3 to 6 | 3a2; a pass over the points below |
| **3c. Drawn-way legs (Piece 1) & turn (Piece 2)** | Piece 1 (`825f09246`, `7036e7d01`, verified & pushed): measure + feet hold; Piece 2 (`3c-3` `af85a5ef8`, `3c-4`, written uncompiled): `lowerBody` composer + smoothed lower-body turn + B1–B4 & Piece 1 verify fixes | 3a; `origin/main` (`ce5df30c3`) merged in |

**3a, what commits 1 and 2 take in besides:**
- *The root's way.* A frame's root is a displacement from the rest: the file's translation less the rest's. In idle and walk its height is replaced by the ground fit. An overlay's height becomes the layer's drop; an overlay that moves the root sideways or ahead by more than 1e-5 m is refused by name.
- *The idle's phase* is counted in turns, while `phase_for` returns radians. Two actors with different seeds stand at different places of the loop.
- *JSON chunks are padded with spaces and binary ones with zeros*, as glTF has it; the made-up figure's JSON is of a length that needs padding.
- *`lowerBody` and `manifest::merge` leave commit 2.* Nothing reads them there. The first comes with 3c and the second with 3b, each with its tests.
- *Late-start strikes leave step 3a.* The late start comes with `main`'s `Table::play_attack(handle, windup_seconds: f32, elapsed_seconds: f64)` from `task/bash-swings-main`, so `core/src/actors/table.rs` stays unchanged in step 3a and `start_attack_at` is omitted.
- *Every match on a kind of figure* changes with the type, the tests' own in `manifest.rs` among them. The played figure's test makes the shared content that `kind_files` asks for.
- *An overlay's beginning and end* are measured by playing it over the edge and not by reckoning one pose twice. A speed's smallest step (1/256 m/s) moves the root by up to 3.7 mm, and that is told apart from a jump.

**3a2, why it is a step of its own:** the check of 3a's fixes found two more ways for a strange file to stall the loading or to make a pose that is not finite (`gpc21:/opt/coding/share/mork/moving-zombie/step3a-check.md`). Limits set one by one, each where a fault was found, leave the next one open. So 3a ends as the reader of mork's own figure, and the rest is settled by two rules. Nothing of it goes to main before they stand.
- *One table of limits.* Every number a file brings has its limit in one place at the head of `figure.rs`, and what is worked out from numbers within their limits is finite because of them. No length is over 100 m: a vertex, a rest, a root's way in a clip. Every pass over the file takes a time that grows with its size and no faster. The keys' least distance allows for a file's own rounding of its times. What a file requires by `extensionsRequired` is read before anything else.
- *One ground fit.* A looping figure is put on the ground once, after its walk, its strike, the turn of its head and its flinch, and lowered by the drops of both layers together. The fit in between goes, and with it the jump that a turned head leaves at a flinch's edge.
- *What stays open, and is said in the design:* letting go of a joint that is half a turn away from its rest has no smooth way, whichever way it is reckoned. Where a clip's freed joint passes that point while it is let go, the arm jumps.

**3b, what is settled before it is built:**
- `mork-assets` checks a set's figures against the merged manifest when it fetches and not only when it unpacks. Proof: a cold fetch of the preview set.
- The bake keeps three checks that the round lost: the toe's way over the whole time it is within 30 mm of the ground, the landing told by itself; the knee's speed against the hip, between keys; and a planted foot's way in a steady step to the side.
- The right foot's landing (74 mm of way in the last 30 mm of height) is the artist's and stays: the owner took the mended walk with it (2026-12-25). The check holds it at what it is, so that it doesn't grow.
- The zombie's kind takes the fields its `spacing` and `bash` have on main by then, and its wind-up is the strike's own (0.40 s, main's is 0.45).
- The bounds on the poses are derived again for what is really compared: the thigh's and calf's corners, the decoded turns, the clock of the keys. Only then is anything held against them.
- How often a test's process loads the figure is counted (`Rigs::footprint` loads it too).

**3c (`DESIGN.md` part 3), cut in two:**
- **Piece 1 (built first — the feet hold + measurement):** `origin/main` (`ce5df30c3`, holding `b9d4e3869` carry, `16f4ab36a` `lod.rs`, `d6ff26ae4` 32-hunter crowds, and limb-by-limb actor light with 12-byte actor instances) is merged in already. **Merge gate (settled by Piece 2 + no-`lower_body` Rule A):** figures with `lower_body` (`demo-zombie-own`) turn their legs toward smoothed drawn velocity; figures without `lower_body` (`base` shambler) follow Rule A — drawn-way length `dx.hypot(dz)` — so neither glides sideways on still legs at doors, with `drawn_feet` asserting bounds on both sets. In `core/src/actors/table.rs` and `rigs.rs`, every mob's `gait_phase` and walk/idle `blend_speed` follow the drawn displacement projected onto facing, `s = max(0, Δp_xz · f_hat)`, reduced modulo the full clip distance `stride_metres * cycles` (multi-cycle safe). Told velocity's direction drops out: any sideways (`±90°`) or backward drawn displacement yields `s = 0` even when told velocity is oblique, and forward easing steps along with the body. `blend_speed` (`tau = 0.08 s`, `v_cap = 2·v_b`) holds full walk across `<= 55 ms` late-word stalls, settles pack-held hunters to idle, and ramps smoothly from rest when a pack-held hunter is released; `Table::place_at_once` resets `last_drawn` and clears `actor.held = false` for mobs only (leaving dolls untouched; `Remotes::follow` changes one line; `Table::place`, `Remotes::advance`, `compose.rs`, `Doll`, and `table.rs`'s lamp-shadows contract between `rows()` and `pump_arguments_valid` stay untouched). Legs do not turn yet. Commit `3c-1` adds an ignored trace exporter in `server/src/sim/pack/feet_traces.rs` (sharing `pack.rs`'s course and crowd runners where small and keeping doorway, shove, and 32-hunter crowd traces with player positions for Piece 2) and an ignored real-palette / real-codec replay harness at `capi/src/remotes/tests/feet.rs` beside `walk.rs` (zero new public `capi` API) that measures `zombie_1`'s authored `ballRefRest` foot point, prints all figures, asserts `<= 50 mm` straight-walk planted-foot slide on freshly posed frames across `+Z`, east, west, and slant headings for `zombie_1` (failing on today's rule, passing after `3c-2`), asserts `<= 2 mm` agreement against synthetic `AsDrawn` on freshly posed frames only, tracks each doorway planted stay in one continuous track, reads held far frames from the shown pose's gait, starts whole-stop braking where `walk.rs` starts it (up to `1.3 m` ease-back at `3 m/s`, outside the limit), measures a pack-held-then-released hunter, and replays the 32-hunter crowd traces at the server's real cadence (`others_every_tick` nearest every tick, rest every `floor_interval` ticks staggered) against today's rule and the player-seen standing-crowd bound (in any 1-second window where the drawn body stays within `0.1 m`: `<= +1` walk-share `0.5`-crossing above the same rule on the zero-delay server path, and `<= +0.1 m` leg step above forward drawn body motion; Commit 3 `back_debt` was tested against this bound and dropped after failing both it and the floor glide limit — figures under "Before main"). Commit `3c-2` lands Piece 1 and updates `server/tests/world.rs`'s far bench while keeping the posed-share check tied to `stand.shipped` and removing dead hold-in-place scaffolding. The horde's session reviews `DESIGN.md`'s change list before merge.
- **Piece 2 (lower-body turn — designed & written uncompiled in commits `3c-3` and `3c-4` below):** turns the whole figure toward smoothed drawn velocity (`tau_u = 0.20 s`, `v = 0.40..0.90 m/s`, `omega = 300 deg/s` walking / instant when `w < 0.1`) up to `180°` the shorter way round, unwinding `spine_01..spine_03` (`1/3` each) by at most `60°` via `extras.mork.lowerBody`, and folds in both Piece 1 verification fixes in `feet.rs` (fail loudly on missing/empty/incomplete traces; per-window cadence split).

## Prerequisites and constraints
- **Ordering rule:** the reader comes first (commits 1–2), then what needs UAL's files (commits 3–6). Step 3c Piece 1 builds on the already-merged `origin/main` (`ce5df30c3`), landing measurement + trace export (`3c-1`) and drawn-way gait + blend + `place_at_once` (`3c-2`). Piece 2 follows after Piece 1's traces are examined.
- **Branch base:** `origin/main` (`ce5df30c3`) is merged into `task/moving-zombie`, bringing `b9d4e3869` (`task/steady-walkers`, `D-HKFKA4OYWIGSJOTG`), `16f4ab36a` (`lod.rs` `GridScratch`, `136 / 158 s` suite, `22 s` headroom), `d6ff26ae4` (`task/crowd-at-rest` 32-hunter crowds), and limb-by-limb actor light (`table.rs` `write_shade_poses`/`shade_poses_match`, `rigs.rs` `BoneSphere`, 12-byte instances).
- **UAL's files:** UAL1 (`69591853…`) and the artist's UAL2 (`8cee20ab…`) are at `https://github.com/bvbahr/mork/releases/download/ual-source-1/UAL1_Standard.glb` and `…/UAL2_Standard.glb`. Commits 1, 2, and `3c-2` need neither file.
- **Suite headroom:** `origin/main` stands at `136 s / 158 s` (`22 s` headroom). `cargo nextest` spawns one OS process per `#[test]` function; every commit states its exact process count and wall-time share.
- **Self-contained green commits:** every commit updates every exhaustive match and struct initializer for any type it changes and leaves `mise run check`, `mise run analysis`, and the suite green.

---

## Commit 1: Looping idle with single post-locomotion ground fit

**Waits on:** nothing (no UAL files, no server branch, no owner word).

**Goal:** land `Idle::Loop`, per-actor phase from `phase_for / TAU`, and single post-locomotion ground fitting for looping figures before the glTF reader so `figure.rs` constructs `Idle::Loop` in its final form with zero stopgaps. `core/src/actors/table.rs` stays as `main` has it; late-start strikes come with `main`'s `Table::play_attack`.

| Files | What is made |
|---|---|
| `core/src/actors/rig.rs` | Replace mob's slack/aggravated idle fields with `enum Idle<'a> { Stance { slack, aggravated }, Loop(PoseClip<'a>) }`, and hold overlay clip turns once per clip in `enum OverlayFrames<'a> { Euler(&'a [OverlayFrame<'a>]), Quat(&'a [QuatOverlayFrame<'a>]) }`. |
| `core/src/actors/layers.rs` | Slerp `OverlayFrames::Quat` between keys and release freed figure joints by identity-to-base slerp (half-turn safe); keep `OverlayFrames::Euler` bit-for-bit identical for skelly with a quaternion-axis fallback near 180°; support carried `prior_drop` on re-grounding. |
| `core/src/actors/compose.rs` | Sample `Idle::Loop` at `(idle_time / span + phase_for(seed, 0.0) / TAU)` wrapping across `N` intervals (`pose.rs:86–110`). For `Idle::Loop` only, fit `pose.root[1] = ground_offset(&self.body, pose.rot, GROUND_SMOOTHING, fit)` **once after locomotion at every speed** (`speed <= 0`, slow blend, and full walk), and carry `attack`'s drop into a concurrent `flinch`. Keep `Idle::Stance` completely untouched. |
| `core/src/actors/rigs.rs` | Validate `Idle::Loop` is non-empty, looping, and has positive `span` when finishing a mob kind. |
| `core/tests/actor_conformance.rs` | Update the 3 lines spelling `Idle::Stance`; zero skelly expected values change. |

**Tests and what goes red when broken:**
- `core/src/actors/compose.rs` (`looping_idle_ground_fit_and_seam`): on an in-memory `Idle::Loop` `Humanoid`, tests seam interpolation between key `N-1` and key `0` (no pause/speedup), distinct and deterministic per-actor idle phases from the existing oscillator seed, strike and flinch played at `1/60 s` across their start/end edges (both standalone and flinch-during-strike) over sub-key idle with authored clip motion subtracted (`< 1.0 mm` residual at aligned and offset edges), quaternion overlay slerp midpoint (`IDENTITY -> Rz(90)·Rx(90)`) and finite 90° half-release at exact `[1, 0, 0, 0]` and `1e-7 rad` short for both figure and skelly overlays, continuous `1e-6 m/s` and `idle_blend_speed - 1e-6` boundaries within `1.0 mm` (printing the `0 -> 1/256 m/s` step), and slow-blend soles `>= 0 mm`.
- Existing `actor_conformance.rs` (`orchestrated_humanoids_match`, `low_level_matches`): goes red if `Idle::Stance` moves by even `1e-11`.

**What disproves it:** any `Idle::Loop` overlay/boundary jump `> 1.0 mm`, or any skelly conformance regression.

**Suite cost:** **1 new nextest process** in `mork_core` lib (in-memory synthetic rig); **`< 0.05 s` wall time**.

---

## Commit 2: Standalone glTF figure reader, manifest door, and foreign-figure play

**Waits on:** commit 1 only (no UAL files, no server branch, no owner word).

**Goal:** land the core glTF figure door and manifest/rig plumbing directly on `Idle::Loop`, and prove an accepted **non-UAL foreign figure** loads and **plays** end-to-end through `Manifest` -> `Rigs::load` -> `Table::pump`.

| Files | What is made |
|---|---|
| `core/src/actors/glb.rs` | Harden container header, chunk alignment/bounds, duplicate-chunk, JSON space-padding (refusing zero bytes), and untrusted accessor (`normalized`, `sparse`, buffer `!= 0`, stride, overflow/OOB including `count == 0`) checks. Extend `elements` with `UNSIGNED_BYTE` (`5121`) and `MAT4` (`16` floats). Refuse morph `targets` and `weights`, share `triangle_indices` (adding empty-list refusal and context prefix), and add skinned rigid mesh reader enforcing exact attribute encodings (`POSITION`/`NORMAL` `VEC3` `FLOAT`, `COLOR_0` `VEC4` `FLOAT`, `JOINTS_0` `VEC4` `UNSIGNED_BYTE`\|`UNSIGNED_SHORT`, `WEIGHTS_0` `VEC4` `FLOAT`, `INDICES` `SCALAR` `UNSIGNED_SHORT`\|`UNSIGNED_INT`), finite/valid attributes, single-joint vertex weight (`1.0 ± 1e-5`), joint bounds + parent-first remap, and rejecting mixed-joint triangles naming file, mesh/primitive, and triangle index. |
| `core/src/actors/figure.rs` (new) | Strict glTF figure reader per `DESIGN.md` part 2: binary GLB, no `extensionsRequired`, 1 zero-padded buffer without `uri`, 1 scene whose `nodes` reach mesh and root joint, 1 skin (`<= 64` joints, acyclic single-parent graph, optional `skin.skeleton` at root or an ancestor), parent-first remapping, no joint matrix, unit joint scale (`1e-5`), identity mesh node (without morph `weights`) and non-joint ancestors, `MAT4` IBM/rest match (`1e-5`), `LINEAR` clips (`idle` -> `Idle::Loop`, `walk`, `attack`, `flinch`) capped at `MAX_CLIP_KEYS = 1024` on input and output accessors before decoding, shared per-clip timestamps (`2 <= N <= 1024`, start `0.0`, uniform `dt` in `1 ms..=10 s` within `1e-5 s`), root displacement subtraction (`t_file - t_rest`) on loops, overlay vertical `drop_metres` (`t_rest.y - t_file.y`) refusing sideways/forward movement `> 1e-5 m` by clip and key, finite `duration = (N-1)·dt`, looping `N` distinct keys with `extras.mork.clips.<name>.spanSeconds == N·dt` (`walk.cycles` in `1..=64`, refusing duplicated terminal keys), root-only translations, required `extras.mork` with physical playback ranges (`strideMetres` and `idleBlendSpeed` in `0.01..=100`) and `deny_unknown_fields` (refusing `lowerBody` until 3c), 64-bit quaternion normalisation, quaternion overlays (`OverlayFrames::Quat`), walk-release weights (marking freed bones present), and rest ground-box extents. Every refusal names file plus mesh/primitive/triangle or clip/channel/accessor. |
| `core/src/actors/manifest.rs`, `core/src/actors/rigs.rs`, `core/src/actors/mod.rs` | Add `const FIGURE: &str = "figure"`, `Drawn::Figure(&ModelEntry)`, `FigureFiles`, and `KindFiles::Figure(FigureFiles { name, mesh })` (`manifest::merge` comes in 3b); update `Manifest::elsewhere` to name `manifest.json` and mob, figure, or doll. `Rigs::load` loads `KindFiles::Figure` via `figure::load` into `Figure::Mob`. Update every exhaustive match site in the same commit: `core/src/actors/manifest.rs` (`kinds`, `kind_files`, and test `outcomes`), `core/tests/manifest.rs`, `core/tests/actor_table.rs`, `core/tests/first_person.rs`, and `capi/tests/c_api.rs`. |

**Tests and what goes red when broken:**
- `core/src/actors/figure.rs` (`synthetic_figure_refusals`): builds a tiny in-memory GLB with custom non-UAL joint names, non-zero rest root `(x, y, z)`, rotated rest, unaligned JSON/BIN lengths, and scrambled `skin.joints`; breaks one rule at a time across container/padding/extensions/accessors, mesh/morphs/attributes/weights/empty indices/mixed-joint triangles, scene reachability/skin/`skin.skeleton`/hierarchy/cycles/IBMs, clips/`MAX_CLIP_KEYS` (tiny 1M-key shared accessor on input & output plus valid-buffer 1025-key clip)/clocks (incl. 5 µs non-rising 2-channel clock)/seams/overlay horizontal root moves, and `extras.mork` (including unknown `lowerBody` and values just outside every playback range) and asserts each returns `LoadError::Broken` naming the file and offending location.
- `core/src/actors/figure.rs` (`foreign_figure_loads_and_plays_end_to_end`): verifies direct load (parent-first remap, exact remapped vertex bone indices, valid `skin.skeleton` at root and ancestor, root subtraction, overlay drop, quaternion slerp midpoint `IDENTITY -> Rz(90)·Rx(90)`, `u16` joints/`u32` indices equivalence), then writes the **non-UAL synthetic figure** (`~5 KB`, 6 unrelated bones, 4 clips with asymmetric mixed-axis walk) + its pack `manifest.json` to a scratch folder, resolves it via `Manifest::load` -> `kind_files` using the smallest `SharedContent` built from `test_shared()`, loads it via `Rigs::footprint` + `Rigs::load` (verifying zero leaked bytes and single-bone derived LODs), spawns actors in `Table::new`, verifies isolated quarter-cycle asymmetric walk against an independent 4x4 glTF `World * IBM` + smooth-min ground calculation, pumps standing (`Idle::Loop`, distinct & deterministic seeds), walking, slow-blend, head turn, `start_attack` + advance, and flinch with non-trivial bone transforms and zero heap allocations, and verifies finite palettes at min and max playback parameter extremes at `1/256 m/s` and `[f32::MAX, 0, f32::MAX]`. Goes red if the door is coupled to UAL, reverses walk phase, or fails between manifest, rig, and pump.

**What disproves it:** any malformed GLB silently loads, any mixed-joint triangle reaches `lod.rs`, any exhaustive match fails to compile, or the foreign synthetic figure fails to load and pump end-to-end.

**Suite cost:** **2 new nextest processes** in `mork_core` lib (3 total for step 3a, each loading tiny synthetic `~5 KB` GLBs); **`< 0.05 s` wall time**.

---

## Commit 3: Standalone UAL cache fetcher and uncompressed canonical box bake *(built)*

**Status:** built on `task/moving-zombie` (`c892d4954`). `lowerBody` is omitted from `extras.mork` until step 3c (the reader refuses it). Cross-CPU byte-identity verification on `rob1`, `deb19`, and CI runs via `mise x -- scripts/figures.sh --force`.

| Files | What was built |
|---|---|
| `assets/ual.json` | Pinned sha256, byte size, filename, and `bvbahr/mork` `ual-source-1` release pin for UAL1 (`69591853…`) and artist UAL2 (`8cee20ab…`). |
| `tools/assets/src/{main,lib,pin,cache,unpack}.rs` | Standalone `mork-assets ual` subcommand verifying/fetching UAL through the standing cache + digest verifier (`pin::tests::ual_pin_parses_and_validates`, `cache::tests::ual_cache_verifies_and_refuses_corrupt`). |
| `art/{package.json,tsconfig.json}`, `art/lib/{math,glb,ual,ik,shapes}.ts` | Pure TypeScript UAL reader, two-bone analytical leg IK, rigid box builder, canonical uncompressed binary GLB writer. |
| `art/figures/zombie_1.ts` | Box zombie on 22 UAL joints (sole home of UAL bone names), raw `idle[0]` rest, corrected walk (`+50 mm` L `[20,23,28,31]`, `+34 mm` R `[0,3,17,20]`, stride `1.34 m`), `1.0 s` warped strike (`0.40 s` hit, `20°` holdout), `0.333 s` faded flinch, no `lowerBody`. |
| `tools/figures/{bake.mjs,tsconfig.json}`, `scripts/figures.sh`, `assets/figures.json`, `scripts/check.sh` | `scripts/figures.sh` calls `mork-assets ual`, bakes uncompressed `mork.figures/{manifest.json,assets/models/actors/zombie_1.glb}` (`98,912 B`), enforces all 17 foot/knee/strike/flinch/OBB checks (bisected `30 mm` crossings, `<= 75 mm` landing, `<= 80 mm/key` knee speed, hit never earlier than `0.40 s`), verifies canonical file + pack digests against `assets/figures.json`, and skips unchanged bakes. `scripts/check.sh` type-checks `art/` and `tools/figures/`. |

---

## Commit 4: Independent second reading and 5-bucket figure conformance

**Waits on:** commit 3.

**Goal:** prove `figure.rs` + `compose.rs` match an independent 64-bit reading of UAL1 + UAL2 across all five paper-derived bound buckets (including rest/posed corners, slow blends, and dual overlays), with fixture preparation cleanly separated from skelly's directory wipe.

| Files | What is made |
|---|---|
| `tools/figures/poses.mjs` (new) | Independent 64-bit reader of UAL1 + UAL2 (zero shared code with `bake.mjs`). Writes `$MORK_OUT/fixtures-figures/zombie_1.json` with rest lift & corners, posed foot corners, hit moment, and reference turns/positions across buckets 1–5 (`DESIGN.md` part 6). |
| `scripts/fixtures.sh` | After skelly's `gen.mjs` (which replaces `$MORK_OUT/fixtures` whole), runs `scripts/figures.sh` (producing the baked GLB in the same commit that first consumes it) and runs `poses.mjs` into its **own keyed folder `$MORK_OUT/fixtures-figures`** keyed on `poses.mjs`, `assets/ual.json`, and `node --version`. `fixtures.sh --key` prints the combined key. |
| `core/tests/actor_conformance.rs` | Add 1 new `#[test]` (`figure_zombie_matches_second_reading`) reading the baked GLB and `$MORK_OUT/fixtures-figures/zombie_1.json`, asserting all 5 buckets (turns, joint positions, rest & posed foot corners, ground lift, slow blends, and strike+flinch at overlay keys) against `DESIGN.md` part 6's derived bounds (sidestep cases wait for 3c Piece 2). |

**Tests and what goes red when broken:**
- `core/tests/actor_conformance.rs::figure_zombie_matches_second_reading`: goes red if any joint turn, joint position, or foot corner misses buckets 1–5 (`3.0e-6 rad / 7.0e-6 m` at keys up to `3.5e-5 rad / 5.0e-5 m` for dual overlays over slow blend).
- Cache-key check: editing `poses.mjs` or `assets/ual.json` invalidates `$MORK_OUT/fixtures-figures` without touching `$MORK_OUT/fixtures`.

**What disproves it:** any bucket misses its paper-derived bound, or a cache hit skips regenerating `$MORK_OUT/fixtures-figures` when `poses.mjs` changes.

**Suite cost:** **1 new nextest process** in `actor_conformance.rs`, loading 1 baked `~60 KB` GLB once (`~10–15 ms` load + `~5 ms` checks); **`~0.03–0.05 s` wall time**. `poses.mjs` runs in `scripts/fixtures.sh` prep outside the suite timer.

---

## Commit 5: Combined asset pack inventory, manifest merge wiring, and explicit skelly fixture list *(built)*

**Status:** built on `task/moving-zombie` (`37d724d25`, with `MORK_FIGURES` alignment in the `demo-zombie-own` commit).

| Files | What was built |
|---|---|
| `core/src/actors/manifest.rs` | Added `manifest::merge` enforcing pack isolation and authority uniqueness across models, dolls, and motions (`merge_enforces_authority_and_pack_isolation`). |
| `tools/assets/src/{main,lib,pin,unpack}.rs`, `tools/assets/tests/pin.rs` | Combined `Inventory` over `assets/skelly-release.json` and `assets/figures.json`; `mork-assets fetch` resolves every kind against the merged manifest and verifies every kind's file exists in its pack (refusing missing figure GLBs by name); `unpack_inventory` verifies local pack digests, copies files, merges `manifest.json`, and writes the standing stamp (`combined_inventory_fetch_and_stamp_invalidation`). |
| `content/shared/assets.ts` | Pins `mork.figures` from `assets/figures.json` alongside skelly packs in `assets.json`. |
| `scripts/env.sh`, `scripts/figures.sh`, `mise-tasks/assets` | Honor `MORK_FIGURES` uniformly and run `scripts/figures.sh` before `mork-assets` in `assets_unpack` and `mise-tasks/assets` (`scripts/windows-stage.sh` and server builds stay decoupled). |
| `tools/fixtures/reference.mjs` | Names skelly's mob models explicitly (`bogling`, `gorehorn`, `shambler`); all 14 skelly fixture pose payloads verified byte-identical. |

---

## Commit 6: Consolidated actor table and LOD tests for `demo-zombie-own`

**Waits on:** commit 4 (`main` `16f4ab36a` already settled suite headroom at `136 / 158 s`). (`content/sets/demo-zombie-own.content.ts` is already built in step 3b part 1, keeping base `zombie_1` on the shambler.)

**Goal:** cover `mork.figures/zombie_1` in `demo-zombie-own` under standing table, zero-alloc pump, and derived LOD checks without multiplying nextest process loads.

| Files | What is made |
|---|---|
| `core/tests/actor_table.rs` | Add **1 consolidated `#[test]`** (`figure_kind_plays_and_pumps_without_allocating`) that loads `demo-zombie-own` **once** and exercises: exact footprint, counted spawn/pump (standing and walk-to-stand), zero heap allocations during pump, walking, slow-pace blend (`0.15 m/s`, soles `>= 0`), head turn, `Table::play_attack` (before/at/after hit and past expiry), and flinch. |
| `core/tests/actor_lod.rs` | Add **1 consolidated `#[test]`** (`figure_kind_lods_are_deterministic_and_single_bone`) that loads `demo-zombie-own` **once** and verifies exact footprint, repeat determinism, `mixed_bone_faces == 0`, and every derived level triangle uses one bone. |

**Tests and what goes red when broken:**
- `actor_table.rs::figure_kind_plays_and_pumps_without_allocating`: goes red on footprint mismatch, heap allocation in pump, broken `Idle::Loop` phase/re-grounding, or broken late-start strike through `Table::pump`.
- `actor_lod.rs::figure_kind_lods_are_deterministic_and_single_bone`: goes red if derived LOD generation on a glTF figure is nondeterministic or creates a mixed-bone triangle.

**What disproves it:** any existing actor test breaks, any pump allocates on heap, any derived LOD triangle spans bones, or `demo-zombie-own` fails to compile/load.

**Suite cost:** **2 new nextest processes** (`actor_table` + `actor_lod`), each loading `demo-zombie-own` once (`~40–80 ms` per load, run in parallel by nextest); **`~0.05–0.10 s` wall time**. Base `zombie_1` keeps the shambler, so the 30 existing `actor_table`/`actor_lod` processes add **0** figure loads (`< 0.1 ms` extra manifest entry each).

---

## Commit 3c-1: Real-palette / real-codec measurement harness and `sim::pack` trace export

**Waits on:** `origin/main` (`ce5df30c3`) is merged in. Run before `3c-2` to prove the `50 mm` bound fails on today's told-speed rule and capture a real baseline on `origin/main`'s carry, then run again after `3c-2`.

**Goal:** measure the **real drawn feet** (`Table::palette_row` + `Table::placements()`) through **real wire encode/decode** (`encode_actors`/`encode_actors_part` -> `actors_in`/`actors_part_in`) on `origin/main`'s carry and real `sim::pack` doorway, shove, and crowd traces, keeping the exported traces on disk for Piece 2. Zero new public `capi` API, zero spawned server, no `server/tests/servers.txt` entry.

| Files | What is made |
|---|---|
| `server/src/sim/pack.rs`, `server/src/sim/pack/feet_traces.rs` (new) | Move the `#[ignore = "trace export, run by name"]` exporter `export_feet_traces` into `server/src/sim/pack/feet_traces.rs`, reusing `pack.rs`'s `course_recorded` and `crowd_recorded` hooks where small, and driving `sim::pack`'s doorway, pack-shove, and 32-hunter crowd scenarios (writing per-scenario JSON traces with tick rate, 3D wall/door voxel boxes preserving Z, player position on crowd32 traces, and per-tick `ActorState`, `chasing`, `door_bound`, `holding_door`, and `spared`) to `MORK_FEET_TRACES` (defaulting to `/scratch/agent1/mork/moving-zombie/traces`, kept for Piece 2). |
| `capi/src/remotes/tests.rs`, `capi/src/remotes/tests/feet.rs` (new) | Declare `mod feet;` beside `mod walk;` (reusing `super::*` and real client `Told`; `capi/src/lib.rs` stays untouched). Add `#[ignore = "measurement, run by name"]` test `drawn_feet` loading both `demo-zombie-own` (`zombie_1`, measuring its authored `ballRefRest` derived from `foot_{l,r}`'s front-bottom seam vertices matching `art/figures/zombie_1.ts:360`) and `base` (`shambler`, fixed foot sole centre), encoding/decoding every word via `encode_actors`/`encode_actors_part` -> `actors_in`/`actors_part_in`, and transforming each foot point through `table.palette_row(row)` + `table.placements()[row]` (`offset` + `yaw`, matching `client/src/actors_render.c:128-136`) on every frame, asserting `<= 2 mm` agreement against synthetic `AsDrawn` **only on frames posed anew** while reporting held far frames (reading planted foot from the shown pose's gait) on a line of their own. Runs: (1) straight walk `0.9` & `3.0 m/s` along `+Z`, plus asserted `3.0 m/s` walks facing east, west, and a `+45°` slant, at `60` & `144 fps`, on-time and `1, 17, 21, 35 ms` late floor words + `Words::LostOne`; (2) **whole stop** starting braking where `walk.rs` starts it (`event = 46`, braking from tick 47 onward) until the zombie stands still (up to `1.3 m` of easing back at `3 m/s`, outside the `50 mm` limit); (3) `stand`-pinned pack hold (`gait_phase`, `blend_speed`, and blend-out foot move); (4) **pack-held then released** (`0.08 s` blend starting from rest after standing still); (5) far mobs (`every = 2, 3`), reporting **freshly posed** wander and asserted `<= 2 mm` synthetic comparison separately from **held-frame** wander on its own line; (6) exported `sim::pack` doorway traces swept across starting gait phases `0..8` eighths with one continuous track per planted stay (`entry`, `slide`, `exit`, `crossing`, `overall`), pack-shove / 32-hunter crowd traces, and a second **cadenced replay** of `crowd32_standing`, `crowd32_walking`, and `crowd32_hold_release` using `ServerContent`'s real `others_every_tick` (`16`) nearest every tick and staggered `floor_interval` (`15`) ticks for the rest through real `Told`, printing per-hunter excess walk-share `0.5`-crossings over the zero-delay server path and excess leg steps over forward drawn body motion beside today's rule and asserting the player-seen standing-crowd bound (`<= +1` crossing and `<= +0.1 m` excess step in any 1 s window where the drawn body stays within `0.1 m`). Prints every figure first, then asserts the `<= 50 mm` limit, `<= 2 mm` synthetic match, and cadenced standing-crowd bound. |

**Disproof bounds (from spec/physics before running; checked after `3c-2`, exceptions listed in `DESIGN.md` part 3):**
- `zombie_1` straight-walk planted foot wander `> 50.0 mm` on any freshly posed steady stay (`0..35 ms` late floor words, `0.9` & `3.0 m/s`, `+Z`, east, west, and slant headings, `60` & `144 fps`, near or far `every = 2, 3`) — **asserted in `drawn_feet`**, must fail on `3c-1` (today's rule: measured `163.7 / 137.8 mm` near `3 m/s 35 ms late`, `159.3 / 137.8 mm` far `every = 2`, `163.7 / 135.5 mm` far `every = 3`) and pass on `3c-2` (measured `15.2–16.5 mm` across every near and far case). (`base` shambler `3 m/s 35 ms late` measured `392.3 -> 280.4 mm` at `60 fps` and `356.7 -> 282.2 mm` at `144 fps` on main's carry, replacing earlier un-carried synthetic figures `381.8 -> 270.2 / 352.0 -> 271.1 mm`.)
- Walk weight `w < 1.0` during any `<= 35 ms` late-word stall past `0.5 s` carry on a straight-walking mob (`0.9` or `3.0 m/s`, `60` or `144 fps`).
- A `stand`-pinned stationary mob (`Δp_xz = 0`, `v_told > 0`) or any sideways (`±90°`) drawn displacement advancing `gait_phase > 0.0 rad`, or failing to settle to `w < 0.1` in `<= 0.30 s` and `w == 0.0` in `<= 0.90 s`; or a released pack-held hunter failing to ramp from rest over `0.08 s`.
- Any divergence between real `palette_row + placements()` measurement and synthetic `AsDrawn` reference on **freshly posed** straight-walk frames beyond `2 mm` — **asserted in `drawn_feet`** (measured `0.00 mm` across all near and far cases). Held far frames are never compared against synthetic `AsDrawn`, read their planted foot from the shown pose's gait, and are printed on their own line.
- On the cadenced 32-hunter crowd replays (`crowd32_standing`, `crowd32_walking`, `crowd32_hold_release`, `others_every_tick` nearest every tick and rest every `floor_interval` ticks staggered), in any 1-second window where a hunter's **drawn** body stays within `0.1 m`, crossing `w = 0.5` more than `+1` above the same rule on the zero-delay server path or stepping `> 0.1 m` more than the drawn body moved forward — **asserted in `drawn_feet`** (results and dropped Commit 3 evaluation recorded under "Before main").

**Fault it goes red with:** compile/clippy failure if wire codec or `Table` accessors drift; on ignored run, `drawn_feet` fails its `<= 50.0 mm` straight-walk assertion under today's told-speed rule (`3c-1`) and passes only once Piece 1 (`3c-2`) holds planted feet on freshly posed frames.

**Suite cost:** **0 ordinary nextest processes** (`#[ignore]`); **`0.00 s`** added to default `mise run test`.

---

## Commit 3c-2: Piece 1 — drawn-way facing-projected mob gait, smoothed blend, multi-cycle phase, and `Table::place_at_once`

**Waits on:** commit `3c-1` (independent of UAL files; ready for horde-session review before merge). **Merge gate to `main`:** closed — Piece 2 (legs turn for figures with `lower_body`) and the no-`lower_body` Rule A gait fix (drawn-way length `dx.hypot(dz)`) both pass `drawn_feet` on `base` and `demo-zombie-own`, so neither set glides sideways on still legs at doors.

**Goal:** make every mob's feet hold on straight walks across late words without turning legs yet, stop any sideways/backward drawn displacement from marching ahead (even under oblique told velocity), preserve multi-cycle walk phase, invalidate far held mob poses on snaps/teleports via `Table::place_at_once` while leaving dolls untouched, and keep `compose.rs` (D-BRIC4XEFD4VCJ7SO), `Doll`, and `table.rs`'s lamp-shadows region (`rows()..pump_arguments_valid`) untouched.

| Files | What is made |
|---|---|
| `core/src/actors/rigs.rs` | Store validated finite positive `clip_distance = stride_metres * cycles` (and validate finite positive `gait_period = TAU * cycles`) on `Figure::Mob` in `finish_mob`. |
| `core/src/actors/table.rs` | Add `last_drawn: MorkPosition`, `blend_speed: f64`, `drawn: bool` to `MobState` (init in `Table::spawn`: `last_drawn = position`, `blend_speed = 0.0`, `drawn = false`). Add `Table::place_at_once(handle, position)` setting `actor.position = position`, and for mobs only setting `mob.last_drawn = position` and clearing `actor.held = false` (leaving dolls bit-for-bit as `Table::place` leaves them). In `Table::pump_standing` pass 1, run `position.moved` and `stand` *before* advancing `actor.figure`; for mobs read `Δp_xz = mob.last_drawn.to(&actor.position)`, update `mob.last_drawn = actor.position`, compute `s = max(0, Δp_xz · f_hat)` (told velocity's direction drops out), advance `gait_phase` by `(s % clip_distance) / stride_metres * TAU` wrapped via `rem_euclid(gait_period)` (clamped `< gait_period`), and on `dt > 0` update `blend_speed` (`tau = 0.08 s`, `v_sample = min(s / dt, 2·v_b)`, first-pump init when `!drawn`, zero-snap `< 1e-4·v_b` when `v_sample <= 0`). In `Actor::input`, pass `if mob.drawn { mob.blend_speed } else { self.motion.speed() }` for mobs. `DollState` untouched; `handles`, `ranges`, `placements`, palette rows, and everything between `rows()` and `pump_arguments_valid` stay completely untouched for lamp shadows. Record actual `size_of::<MobState/FigureState/Actor/Slot>()` in build notes (never assert a guessed byte count). |
| `capi/src/remotes.rs` | Change one line in `Remotes::follow` (`line 711`: `table.place(handle, goal)` -> `table.place_at_once(handle, goal)`) when `far || teleported`. `Remotes::advance` stays untouched. |
| `core/tests/actor_table.rs` | Switch the 5 far/near snap teleports (`lines 1309, 1320, 1346, 1353, 1354`) to `table.place_at_once`; **keep `line 1454` on `table.place`** (continuous LOD-boundary crossing while held, where `actor.held` must stay `true`); and verify a far held doll keeps its held pose across `place_at_once`. |
| `server/tests/world.rs` | In `actors_pump::STANDS`, set `"far, as shipped"` `eye: [-700.0, 0.0, 0.0]` so all 256 actors stay `>= 152 m > 35 m` across both `PACES` (`41,200` pumps, `<= 549 m` travel) and walking actors keep walking freely; tie `assert_eq!(table.posed(), share, ...)` to `stand.shipped` and remove dead `Stand::holds`, `Member::stands`, and the `hold` branch of `script`. |
| `capi/src/remotes/tests.rs` | Extend existing mob test (`0` new processes) with an along-travel teleport snap (`0` extra gait advance) and a `35 ms` stall past `0.5 s` carry (asserting intermediate stalled-frame `0` advance, `w == 1.0`, and exact catch-up phase). |

**Tests and the exact fault each goes red with (Finding 9):**
- `core/src/actors/table.rs` (`mob_drawn_gait_blend_and_shoves` — 1 new unit test, placed after `impl Kind<'_>` outside `rows()..pump_arguments_valid`):
  1. **Late-word stall + catch-up with intermediate assertions** (`0, 1, 17, 35 ms` at `0.9` & `3.0 m/s`, `60` & `144 fps`): asserts `gait_phase` advances `0.0` *during every stalled frame*, `w == 1.0` *on every stalled frame*, and total phase matches drawn distance *after catch-up*. *Goes red if `gait_phase` still reads `motion.speed() * dt`, if opposite stall/catch-up errors cancel, or if `blend_speed` is unsmoothed/uncapped.*
  2. **`stand`-pinned pack hold (`Δp = 0`, `v_told = 0.5..3.0 m/s`), backward push (`Δp · f_hat < 0`), and pack-held-then-released ramp from rest:** pins actor inside `pump_standing`'s `stand` callback (NOT `place` before pumping), asserts `position_of == origin`, `0.0` gait advance, `w < 0.1` in `<= 0.26 s`, and exact `0.0` in `<= 0.85 s`, then releases the pin and verifies `blend_speed` ramps smoothly from `0.0` over `0.08 s` (`w < 1.0` during initial frames, hitting `w == 1.0` by `~56–67 ms`). *Goes red if `stand` runs after mob advance, if negative projection isn't clamped, if zero-snap is missing, or if release jumps straight to `v_told`.*
  3. **Sideways drawn displacement (`±90°` steady & alternating at `0.30` and `3.0 m/s`, AND sideways drawn displacement with oblique `+45°` told velocity), backward (`180°`), diagonal (`45°`), forward easing with `v_told == 0`, and non-`+Z` headings (east `+PI/2`, west `-PI/2`, slant `+PI/4` including forward walk, both perpendicular shoves with oblique told velocity, backward shove, and `+60°` angled shove):** asserts `0.0` gait advance and `w -> 0.0` on all `±90°` and `180°` moves, exact `cos` projection on diagonal/angled moves, and exact forward step on east/west/slant walks. *Goes red if the projection is replaced by `max(0, dz)` or if the two-step `v_hat` rule is used instead of `s = max(0, Δp_xz · f_hat)`.*
  4. **Multi-cycle clip (`cycles = 2`, synthetic 2-cycle `Figure::Mob`):** both multi-step moves (`1.0, 1.5, 2.0, 2.5` strides) and a **single drawn step longer than one stride and shorter than the clip** (`1.5 * STRIDE` and `1.25 * STRIDE` in one pump) advance `gait_phase` to `1.5 * TAU` and `1.25 * TAU`. *Goes red if distance is reduced modulo `stride_metres` instead of `clip_distance = stride_metres * cycles`.*
  5. **Along-travel `place_at_once` teleport (`+20 m` along `+Z` with `heading = 0`, `v = [0, 0, 3.0]`) + far-held teleport invalidation:** asserts `place_at_once` followed by 1 walking pump advances exactly 1 frame (not `20 m`), `dt == 0` preserves `!drawn` `motion.speed()` with no `NaN`, and `place_at_once` on a far held mob during an off-phase pump clears `actor.held` and re-poses afresh (while `actor_table.rs` asserts a far held doll keeps its held pose across `place_at_once`). *Goes red if `place_at_once` omits resetting `last_drawn`, omits clearing `actor.held` for mobs, or clears `actor.held` for dolls.*
  6. **Far mobs (`every = 2, 3, 5`) and vertical `stand`:** asserts `0.0` posed-frame drift vs `every = 1` and zero vertical contribution to `s` (`Doll` invariance is held by `actor_table.rs`, `doll.rs`, and `capi/src/remotes/tests.rs`). *Goes red if pass 1 skips held far mobs or includes `Δy`.*
- Existing tests staying green: `capi/src/crowd/tests.rs` (pre-pump `common.speed`), `capi/src/remotes/tests.rs` (`Doll` speed, mob gait), `capi/src/remotes/tests/walk.rs`, `core/tests/actor_table.rs` (`Stagger::check`, incl. held LOD crossing at line 1454), `core/tests/doll.rs`, and `core/tests/actor_conformance.rs` (skelly fixtures).
- **Re-run Commit `3c-1`'s `export_feet_traces` and `drawn_feet`** on the integrated branch to verify `drawn_feet`'s `<= 50.0 mm` assertion and every `3c-1` disproof bound pass, and archive the doorway/shove traces for Piece 2.

**What disproves it:** `drawn_feet` still fails `<= 50.0 mm` after `3c-2`, any other disproof bound in `3c-1` or the 6 unit checks above fails, `world.rs` far bench actors decay to idle or miss the posed-share check, or any skelly / `Doll` / `Stagger::check` / lamp-shadows test regresses.

**Suite cost:** **1 new unit nextest process** in `mork_core` lib (`~2 ms` CPU); **`< 0.05 s` wall time**.

---

## Before main

**Merge gate:** closed across both sets — figures with `lower_body` (`demo-zombie-own`) turn their legs toward smoothed drawn velocity (Piece 2), and figures without `lower_body` (`base` shambler) follow Rule A — drawn-way length `dx.hypot(dz)` — with `drawn_feet` asserting all bounds on both sets so neither glides sideways on still legs at doors.

Rare edge cases in step 3c that do no lasting harm, recorded with what each costs a player:
1. **`Remotes::advance` `> 1024 m` easing fallback (`capi/src/remotes.rs:1072`):** `here.moved(by).unwrap_or(goal)` still writes through `table.place` rather than `table.place_at_once`. A remote actor more than `1024 m` off is normally caught by `Remotes::follow`'s `far || teleported` snap (`place_at_once`), so this fallback triggers only if an eased step itself exceeds `1024 m`; it costs a player at most one unanchored stride phase jump on an unreachable extreme.
2. **Far-mob held-frame foot ride (`distance >= 35 m`, `every = k`, `D-YZQBGPZWBIGG2DPM`):** between posed pumps the cached palette row rides with `MorkPlacement::offset` (`50 mm` per held frame at `3 m/s, 60 fps`, up to `~100–155 mm` if a late-word catch-up lands on a held frame). Barely visible past `35 m`; deferred unless the owner tightens far pose cadence.
3. **Whole-stop residual ease-back (`D-HKFKA4OYWIGSJOTG`):** if braking begins right after a 15-tick floor word at `3.0 m/s`, the carry overshoots `1.300 m` and eases back `1.300 m` (`1.883 / 1.875 s` to standstill) while a `lower_body` figure's legs freeze (`0.0000 rad` ease-back gait) and blend into idle. Rare worst-case timing owned by carry/stop easing, not gait; no lasting harm once the zombie comes to rest.
4. **Standing-crowd arrival/release crossings on outer hunters (Point 9 ruling, Commit 3 `back_debt` dropped; cadence split mended per `feet-piece1-verify.md` #2 by each hunter's telling cadence in that very 1 s window):** under the player-seen crowd measure (1 s windows where the drawn body stays within `0.1 m`, excess `w = 0.5` crossings above zero-delay server path `<= +1/s`, excess leg steps above drawn forward body motion `<= 0.1 m`), Piece 1 already passes excess leg distance across every crowd (`<= 0.099 m <= 0.1 m`, vs today `0.177 / 0.274 m`) and settles to `0/s, 0.000 m` once standing at rest, but during arrival/release jostling some hunters exceed `+1/s` excess crossings:
   - `crowd32_standing`: `5/32` failed (`[8, 11, 12, 13, 31]`; today `+4/s, 0.177 m`) — sorted by that second's cadence: `2` in `pureFloor` (`[11, 31]`, `+2/s`), `2` in `mixed` (`[8, 13]`, `+3/s`), `2` in `pureEvery` (`[8, 12]`, `+3/s`; hunter 8 fails in both mixed and pureEvery windows).
   - `crowd32_hold_release`: `4/32` failed (today `+3/s, 0.274 m`) — sorted by that second's cadence: all `4` in `pureFloor` (`[1, 9, 11, 31]`, `+3/s`), `0` in `mixed` (`+0/s`), `0` in `pureEvery` (`+1/s`).
   - `crowd32_walking`: `0/32` failed (`+0/s, 0.000 m`; today `+1/s`).
   Commit 3 (`back_debt`) was tested and dropped per ruling: it still failed crossings (`2/32` standing up to `+4/s`, `1/32` hold_release `+2/s`) and failed the floor glide bound on `held_5s` (`15/15 > 0.3 m`, longest `0.558 m`, vs bound `<= 2/15`; without Commit 3 all glide cases are `0.000 m`, `0/15`). Player cost: brief extra stand/walk leg flicks on a few jostled hunters while a dense 32-mob pack settles or breaks, with `< 0.1 m` leg step and `0/s` once settled; no lasting harm.
5. **Piece 2 B2(a) per-trace stay-slide overshoots vs `main` (`2/10` uncadenced traces, `0/3` cadenced):** across all 10 traces Piece 2 beats `main`'s mean stay slide per metre drawn (real code **`0.275` vs `0.352 m/m`**, matching paper `0.275 vs 0.352`), beats `main` on all 3 cadenced 32-hunter crowds (`hold_release 0.255 < 0.577`, `standing 0.183 < 0.264`, `walking 0.454 < 0.593`), and beats `main` on `8/10` uncadenced traces (including `crowd32_standing 0.161 < 0.170`), leaving only `2/10` doorway traces slightly over `main` (`lone_door 0.155` vs `0.135`, paper `0.154/0.134`; `opposite_door_1v1 0.238` vs `0.228`, paper `0.243/0.227`). Both are listed with individual ceilings rounded up to the next hundredth in `feet.rs::B2A_KNOWN_OVER` (`lone_door <= 0.16`, `opposite_door_1v1 <= 0.25`); any unlisted miss or listed regression fails `drawn_feet`. Player cost: brief extra planted-foot slide on the few single-doorway corner transition frames.
6. **Piece 2 B2(b) still-leg stretches past `0.30 m` (`2/10` uncadenced + `1/3` cadenced):** `1440 deg/s` stand-turn (slowest of `720 -> 0.761/0.792 m`, `900 -> 0.680/0.706 m`, `1440 -> 0.569/0.569 m` on paper; **`0.554 m`** in real code) brings all 5 doorway traces under `0.30 m` (`<= 0.295 m`, `beside_door_pair 0.295 m`), leaving `8/10` uncadenced and `2/3` cadenced (`crowd32_standing[cad] 0.288 m`) `<= 0.30 m`, with `3` traces over `0.30 m`: `pack8_wall 0.554 m` (paper `0.569`), `crowd32_walking 0.534 m` (paper `0.534`), and `crowd32_walking[cad] 0.527 m` (paper `0.526`). All three stand in `feet.rs::B2B_KNOWN_OVER` with individual ceilings rounded up to the next hundredth (`pack8_wall <= 0.57`, `crowd32_walking <= 0.54`, `crowd32_walking[cad] <= 0.53`); any unlisted trace over `0.30 m` or listed trace past its own ceiling fails `drawn_feet`. Player cost: up to `0.55 m` of slow still-leg glide when a jammed hunter is pushed slowly below `v_lo = 0.60 m/s`.

---

## Commit 3c-3: Piece 2 — composer `turn_lower_body`, `extras.mork.lowerBody`, and baked `zombie_1.glb` *(written uncompiled, `af85a5ef8`)*

**Waits on:** Piece 1 (`825f09246`, `7036e7d01`, pushed).

**Goal:** add the figure-owned `lowerBody` data door, `Humanoid::turn_lower_body` (whole-figure yaw up to `180°` with world-frame conjugated spine unwind clamped to `yaw_limit`), and bake `zombie_1.glb` (`spine_01..spine_03`, `1/3` each, `yawLimitDeg: 60`) while keeping skelly (`lower_body: None`, `D-BRIC4XEFD4VCJ7SO`) and `MobInput::lower_body_turn == 0.0` bit-for-bit untouched.

| Files | What is made |
|---|---|
| `core/src/actors/rig.rs`, `core/src/actors/rigs.rs` | Add `SpineShare { bone: usize, share: f64 }`, `MobLowerBody<'a> { yaw_limit: f64, spine: &'a [SpineShare] }`, and `Humanoid::lower_body: Option<MobLowerBody<'a>>` (`None` on skelly `from_json`). Validate `lower_body` in `rigs.rs::finish_mob` (`yaw_limit` finite in `(0, PI/2]`, non-empty unique bones below root in strict parent-before-child order, finite positive shares summing to `1.0 ± 1e-5`). |
| `core/src/actors/compose.rs`, `core/tests/actor_conformance.rs` | Add `MobInput::lower_body_turn: f64` (`0.0` default; explicit in `actor_conformance.rs` initializer). At the end of `Humanoid::compose_pose` (after locomotion, overlays, head turn, and `ground_offset`), when `lower_body_turn != 0.0` and `self.lower_body.is_some()`, call `Humanoid::turn_lower_body` rotating `pose.root` and `pose.rot[0]` by `rot_y(turn_deg)` and unwinding `lower.spine` parent-first in world frame by `turn.clamp(-yaw_limit, yaw_limit)`. Add 1 unit test `lower_body_turn_rotates_root_unwinds_spine_and_keeps_ground_fit` checking displaced `pose.root`/foot rotation, `±60°` chest invariance, `±90°`/`±120°`/`±180°` leftover upper-body turn, `ground_offset` invariance, and `lower_body: None` invariance. |
| `core/src/actors/figure.rs` | Parse optional `extras.mork.lowerBody` (`yawLimitDeg`, `spine`) against `figure.rs`'s limit table (remapping skin bone indices after parent-first reorder and refusing invalid yaw limits, missing/root/duplicate/out-of-order spine bones, non-positive shares, and share sums off `1.0 ± 1e-5` by file and field name). Extend `synthetic_figure_refusals` and `foreign_figure_loads_and_plays_end_to_end`. |
| `art/lib/glb.ts`, `art/figures/zombie_1.ts`, `tools/figures/bake.mjs`, `assets/figures.json` | Add `LowerBodySpec` to `glb.ts`; author `lowerBody: { yawLimitDeg: 60, spine: [{ spine_01, 1/3 }, { spine_02, 1/3 }, { spine_03, 1/3 }] }` in `zombie_1.ts`; verify `lowerBody` schema and world-frame spine unwind (`7.6e-14°`, `0.0 mm` Y) in `bake.mjs`; re-bake under pure Node (all 26 checks PASS, `99,092 B`, glb `eac446437bb9`, pack `8fbb97834f71`, min margin `+0.95 mm`) and pin in `assets/figures.json`. |

**Faults it goes red with:** omitting `pose.root` rotation fails the displaced-foot check; wrong spine unwind sign or non-world-frame axis fails chest-aim alignment on pitched bones; breaking `lower_body` validation accepts bad GLBs in `synthetic_figure_refusals`; touching skelly breaks `actor_conformance`.

**Suite cost:** **1 new unit nextest process** in `mork_core` lib (`compose.rs`); **`< 0.05 s` wall time**.

---

## Commit 3c-4: Piece 2 — smoothed lower-body turn in `table.rs`, `feet.rs` B1–B4 & verify fixes, and docs *(written uncompiled)*

**Waits on:** Commit `3c-3` (`af85a5ef8`).

**Goal:** land the ruled Piece 2 table law (`tau_u = 0.20 s`, `v = 0.40..0.90 m/s`, `omega = 300 deg/s` walking / instant when `w < 0.1`), add unit tests in `table.rs`, update `capi/src/remotes/tests/feet.rs` with bounds B1–B4 and both Piece 1 verification fixes (`feet-piece1-verify.md`), and record why B1 and B2 changed.

**Why bounds B1 and B2 changed from the initial Piece 2 draft (`looks-zombie-legs-2.md`):**
- **B1 (wall stays):** a `10°` leg misalignment over a `0.67 m` half-stride slides `0.67 · sin(10°) = 118 mm` by geometry alone; `50 mm` allows at most `4.3°`, and a yaw change during a stay slides the planted foot too. B1 therefore gates doorway wall stays where legs align within `<= 4°` of drawn travel and facing yaw changes `<= 4°` across the stay, asserting `<= 50 mm` and printing the covered share of wall stays (paper run 2: **`44.9 mm <= 50 mm`**, `74/1168 = 6.3%` covered, vs `151.1 mm` on `main`).
- **B2 (whole doorway and crowd traces):** comparing single still-leg stays against `main`'s marching stays is not apples to apples. B2 splits into **B2(a)** total stay slide per metre drawn across all 10 traces (`< main`; paper run 2: **`0.333 < 0.352 m/m`**, `6/10` + `3/3` cadenced beat `main`, `4/10` overshoots under "Before main") and **B2(b)** longest horizontal stretch on still legs (`w < 0.5`) outside `< 0.1 m / 1 s` shoves (`<= 0.30 m` target; paper run 2: instant stand-turn cut `1.597 -> 0.585 m`, `6/10` + `2/3` cadenced pass, `4/10 + 1/3` over under "Before main").
- **B3 (shoving pack):** in any 1 s window with `< 0.1 m` drawn span across the 3 cadenced 32-hunter crowds (sorted by that second's cadence) plus `pack8_wall` and `flush_pair`, `<= 1` flip `> 30°` L↔R and `<= +1/s` walk-share `0.5`-crossings above Piece 1 (paper run 2: **`0` flips**, **`+1/s`** — PASS).
- **B4 (straight and wandering walks):** `0°` straight walk bit-for-bit identical to Piece 1 (`0` diffs), steady `±10°` and slow `0.1 Hz ±10°` `<= 50 mm` (paper run 2: **`30.7 mm`** and **`36.6 mm`**, vs `150.9 / 122.5 mm` on `main` — PASS), fast `0.5 Hz ±10°` printed beside `main` (`149.7 mm` vs `118.6 mm`, info only).

| Files | What is made |
|---|---|
| `core/src/actors/table.rs` | Add `MOB_TURN_VELOCITY_TAU = 0.20`, `MOB_TURN_SPEED_LOW = 0.40`, `MOB_TURN_SPEED_HIGH = 0.90`, `MOB_TURN_RATE = 5*PI/3`, `MOB_STAND_TURN_WEIGHT = 0.1`, and `MobState::{smoothed_velocity, lower_body_turn}` (reset `smoothed_velocity = [0.0; 2]` in `place_at_once`; dolls and `rows()..pump_arguments_valid` untouched). Implement ruled lower-body turn in `Actor::advance_figure` (guarded on `humanoid.lower_body.is_some()` and exact `lower_body_turn == 0.0` short-circuit) and pass `lower_body_turn` in `MobState::input`. Add 1 unit test `mob_lower_body_turn_and_spine_unwind` covering `0°` bit-for-bit match, `45°/90°/105°/180°` turn + real-palette chest aim (`<= 60°` unmoved, leftover past `60°`), across-the-back `+175° <-> -175°` shorter path, Rule 5 instant stand-turn (`w < 0.1`) vs walking `300 deg/s` cap (`w >= 0.1`), figure without `lower_body`, alternating `±90°` shoves cancelling in `u`, and far zombies (`every = 2, 3`). |
| `capi/src/remotes/tests/feet.rs` | Fix Piece 1 verify #1 (fail naming `cargo nextest run -p mork-server -- --ignored export_feet_traces` when traces folder is missing, empty, or lacks any of the 10 `REQUIRED_TRACES`) and #2 (classify each 1 s standing crowd window by that second's cadence `pureFloor` / `mixed` / `pureEvery`). Add `LegacyMainRef` (`main` told-speed reference), B1 wall-stay assertion + coverage share, B2(a) 10-trace mean vs `main` assertion + per-trace print, B2(b) still-leg stretch print, B3 shoving-pack flips + P2-over-P1 crossing assertion, and B4 `0°` bit-for-bit check + `measure_wandering_walks`. |
| `.work/task/U-47SFLRCQGVHL33H7-moving-zombie/{DESIGN,PLAN,STATE}.md` | Document ruled Piece 2 design, one-line ruled-out list, why B1/B2 changed, mended per-window Piece 1 cadence split, Piece 2 Before-main items, Paper Run 2 numbers, and Harvest item on drawing-based hit judgement. |

**Faults it goes red with:** turning on `0°` breaks `straight_bit_diffs == 0`; clamping at `90°` or freezing at `120°` fails `105°/180°` in `table.rs`; unwrapping across `±180°` fails `+175° <-> -175°`; dropping Rule 5 fails the `w < 0.1` snap check; omitting `lower_body.is_some()` turns `no_lower`; deleting or emptying traces dir fails `drawn_feet` naming the exporter command.

**Suite cost:** **1 new unit nextest process** in `mork_core` lib (`table.rs`); **`< 0.05 s` wall time** (`feet.rs` remains `#[ignore]`, `0.00 s` in default suite).

---

## Commits 3c-5 & 3c-6: Piece 2 review fixes — world `leg_heading`, continuous rate, Rule 4 unwind, origin pivot, and B5 (`cbd56cf9c` + top fix commit, written uncompiled)

**Waits on:** Commit `3c-4` (`5dcb14419`). Adds **0** new nextest processes (extends existing `compose.rs`, `table.rs`, and `#[ignore]` `feet.rs` tests).

**Goal:** fix all six points from `legs-piece2-review.md` (three player-visible jumps + three measurement gaps) and enforce B5 across all 10 traces and three dedicated jump tests.

| Commit & files | What is made |
|---|---|
| `3c-5` (`cbd56cf9c`): `core/src/actors/compose.rs`, `tools/figures/bake.mjs` | Add `lower_body_unwind` implementing Rule 4 (`|a|` on `0..yaw_limit`, `yaw_limit` up to `180 - yaw_limit`, `180 - |a|` back to `0` at `±180°`) so `+180°` and `-180°` produce identical poses with no `122°` spine jump (Point 1). Pivot `turn_lower_body` about the actor origin `(0, _, 0)` so facing changes under fixed world legs keep planted feet fixed (`0.0 mm` shift, `0.0 mm` Y drift). Update `compose.rs` test (`+180 == -180`, `+179 -> -179` chest `4°`) and `bake.mjs` check 8 (pure-Node verified 26/26 PASS, `1.7e-13°`, GLB pin unchanged). |
| `3c-6` (`4c2711b03`): `core/src/actors/table.rs`, `capi/src/remotes/tests/feet.rs`, unit docs | Keep world-space `leg_heading: Option<f64>` in `MobState` (Point 3; `face_at_once` clears it, `place_at_once` preserves it); turn rate continuous through `0` at `v_lo = 0.60 m/s` (`tau_u = 0.10 s`, `v_hi = 1.00 m/s`, `omega_walk = 540 deg/s`, `omega_stand = 1440 deg/s` when `w < 0.1` and `|u| >= v_hi`, Point 2); add closed-form `cap_lower_body_chest_step` guaranteeing B5 across `(120°, 180°]`; add `check_b5_no_jumps` for Points 1–3 in `table.rs`. In `feet.rs`: seed `LegacyMainRef` from real post-pre-walk `gait_phase` and pass `&input.common` (`id`, `seed`, live `idle_time`; pre-walk along each doorway actor's starting yaw — Point 4); enforce per-trace B2(a) & B2(b) via `B2A_KNOWN_OVER` and `B2B_KNOWN_OVER` (Point 5); track B1 yaw span on hips' world heading `wrap_pi(yaw + lower_body_turn)` and assert `b1_covered > 0` (Point 6); measure real-palette B5 (`legs`, `chest`, `head`) across all 10 traces and `measure_b5_jump_cases` (Points 1–3, all red on `5dcb14419`). |
| `3c-7` (`8f2f696f9`): `core/src/actors/table.rs`, `capi/src/remotes/tests/feet.rs`, unit docs | Four verification fixes before compile (`legs-fixes-verify.md`): (1) save `Actor::held_yaw` beside far held poses and reuse it on held frames for figures with `lower_body` only (`offset` keeps updating; tested with a 90° facing turn on held frames); (2) add `0.5°` straight-ahead deadband (`MOB_TURN_STRAIGHT_SNAP`) when both goal and legs lie within `0.5°` of facing, running the bit-identity check across east, west, and slant too (plus slow-turn escape test); (3) give P3 a single motion (`Motion::walking(0.0, FRAC_PI_2, false)` + `place` along `+Z`, red on `5dcb14419` with `85°` leg jump); (4) give each trace on `B2A_KNOWN_OVER` (`0.16`, `0.25`) and `B2B_KNOWN_OVER` (`0.54`, `0.57`, `0.53`) its own ceiling rounded up to the next hundredth. |
| `3c-8`: `core/src/actors/{rig,table}.rs`, `capi/src/remotes/tests/feet.rs`, `PLAN.md` | Closed the merge-blocking shambler still-leg glide (`looks-zombie-shambler-gait.md`): figures without `lower_body` (`base` shambler) follow Rule A — drawn-way length `dx.hypot(dz)` — instead of facing-projected Piece 1 (keeping `lower_body` figures identical to the bit), updated `table.rs` unit tests so a sideways push without `lower_body` walks (failing on `2b70cafe8`), and enforced all five pre-registered Rule A bounds on `base` in `drawn_feet`. Rule A passed every bound on the first run. |

**`drawn_feet` results — `base` (`shambler`, Rule A: drawn-way length `dx.hypot(dz)`) and `demo-zombie-own` (`zombie_1`, Piece 2: `tau_u = 0.10 s`, `v = 0.60..1.00 m/s`, `omega_walk = 540 deg/s`, `omega_stand = 1440 deg/s`, on `origin/main` `e79fef67a`):**

| `base` (`shambler`, Rule A) | Pre-registered bound | Real code (`drawn_feet`) | Verdict |
|---|---|---|---|
| **Straight walk** (on time..`35 ms` late, near & far, posed anew) | `<= main`'s worst over same walks (`392.3 mm`) | **`282.7 mm`** vs `main 392.3 mm` (near `3 m/s 35 ms late`: `280.4 / 282.2` vs `main 392.3 / 356.7 mm`; even pace `foot.L 57.0 / foot.R 277.1 mm`) | **PASS** |
| **B2(b)** max still-leg stretch (every trace, cadenced too) | `<= max(0.30 m, main)` on same trace | Non-cadenced worst **`0.032 m`** (was `1.237 m` on `2b70cafe8`; `beside_door_pair 0.000`, `crowd32_hold_release 0.000`, `crowd32_standing 0.032`, `crowd32_walking 0.032`, `flush_pair 0.000`, `lone_door 0.003`, `opposite_door_1v1 0.000`, `opposite_door_4v4 0.002`, `pack8_door 0.011`, `pack8_wall 0.026`); cadenced worst **`0.184 m`** (`hold_release 0.000` vs `main 0.136`, `standing 0.184` vs `main 0.853`, `walking 0.183` vs `main 0.465`) — all `<= 0.30 m` | **PASS** |
| **B2(a)** stay slide / metre drawn (10-trace mean; per-trace) | 10-trace mean `< main`; every trace `<= main + 0.02 m/m` | 10-trace mean **`0.441`** vs `main 0.448 m/m`, `main` walking at the speed its client is told (rounded to `1/256 m/s`); worst over `main` `opposite_door_4v4 0.472` vs `0.460` (`+0.012 <= +0.02`; `crowd32_walking 0.557/0.547`, `pack8_wall 0.470/0.464`, `beside_door_pair 0.607/0.604`, other `6/10` + all `3/3` cadenced beat `main`: `0.576/0.610`, `0.364/0.383`, `0.583/0.606`) | **PASS** |
| **B3** flicks in packed crowd (each cadenced crowd) | flips and raw crossings/s `<= main` on same trace | Flips **`0 / 0 / 0`**; raw crossings/s **`3 <= 3`** (`hold_release`), **`3 <= 5`** (`standing`), **`1 <= 1`** (`walking`) | **PASS** |
| **B5** no jumps (`60 fps`, `<= 24°/frame + |Δfacing|` legs/chest/head) | Not the ordered bound for the legs: `|Δfacing|` was added to their `24°/frame` after the order, because a figure without `lower_body` has legs fixed to its body, which turn with its facing at once, on `main` too | 10-trace max `173.7/173.7/173.7°`, `0.00/0.00/0.00°` beyond the facing's own turn; P3 `90.0°` (`|Δfacing| = 90°`) | As on `main`; the ordered `24°/frame` for legs is not met |

| `demo-zombie-own` (`zombie_1`, Piece 2) | Limit | Paper (`piece2-paper3f.mjs`) | Real code (`drawn_feet`) | Verdict |
|---|---|---|---|---|
| **B1** doorway wall stays (`<= 4°` align & hips world-yaw span) | `<= 50 mm` | `46.7 mm`, `130/1240` (`10.5%`), `main 151.1 mm` | **`41.6 mm`**, `130/1240` (`10.5%`) | **PASS** |
| **B2(a)** stay slide / metre drawn (10-trace mean; 13 traces) | `< main` (`0.352 m/m`), per-trace `<= main` or ceiling | `0.275` vs `main 0.352 m/m`; `8/10 + 3/3` beat `main`; listed `lone_door 0.154/0.134`, `opposite_door_1v1 0.243/0.227` | **`0.275`** vs `main 0.352 m/m`; `8/10 + 3/3` beat `main` (`crowd32_standing 0.161 < 0.170`); listed `lone_door 0.155/0.135 <= 0.16`, `opposite_door_1v1 0.238/0.228 <= 0.25` | **PASS** |
| **B2(b)** max still-leg stretch (`w < 0.5`, excl. `< 0.1 m/1 s` shoves) | `<= 0.30 m` (listed ceilings `0.57/0.54/0.53`) | `0.569 m`; `8/10 + 2/3 <= 0.30 m` (doorways `<= 0.295 m`, `crowd32_standing[cad] 0.288 m`); listed `pack8_wall 0.569`, `crowd32_walking 0.534`, `crowd32_walking[cad] 0.526` | **`0.554 m`**; `8/10 + 2/3 <= 0.30 m` (doorways `<= 0.295 m`, `crowd32_standing[cad] 0.288 m`); listed `pack8_wall 0.554 <= 0.57`, `crowd32_walking 0.534 <= 0.54`, `crowd32_walking[cad] 0.527 <= 0.53` | **PASS** |
| **B3** shoving pack (`< 0.1 m/1 s`, 3 cadenced crowds + `pack8_wall` + `flush_pair`) | `<= 1` flip, `<= +1/s` over Piece 1 | `1` flip, `+1/s` over Piece 1 | **`1` flip** (`crowd32_walking`, `0` on other 4), **`+1/s`** over Piece 1 (`0/32` fail) | **PASS** |
| **B4** straight & wandering walks (`0°`, steady `±10°`, `0.1 Hz ±10°`) | `0°`: `0` bit diffs; `±10°` & `0.1 Hz`: `<= 50 mm` | `0°`: `0` diffs; `±10°`: `16.4 mm` (`main 150.9`); `0.1 Hz`: `22.1 mm` (`main 122.5`); `0.5 Hz` (info): `136.7` (`main 118.6`) | `0°`: **`0` diffs** (all 4 headings `+Z`/E/W/slant, `15.2–16.5 mm`, `|real-synth| 0.00 mm`); `±10°`: **`16.4 mm`** (`main 151.3`); `0.1 Hz`: **`20.5 mm`** (`main 122.5`); `0.5 Hz` (info): `136.7 mm` (`main 118.6`) | **PASS** |
| **B5** no jumps (`60 fps`, `<= 24°/frame` legs, `<= 24°/frame + |Δfacing|` chest/head) | `0.00°` excess across 10 traces & P1–P3 | `0.00°` excess across 10 traces & P1–P3 (`5dcb14419` fails: 10-trace `+161.6°/+157.5°`, P1 `120.1°`, P2 `147.6°`, P3 `85.0°`) | 10-trace max `24.0/124.2/124.2°`, excess **`0.00/0.00/0.00°`**; P1 `24.0/24.0/24.0°` ex **`0.00°`**; P2 `24.0/24.0/24.0°` ex **`0.00°`**; P3 leg@jump `0.01°` max `0.0/60.0/60.0°` ex **`0.00°`** | **PASS** |

---

## Step 3 total suite cost summary

| Commit | New nextest processes | Figure GLB loads | Estimated CPU / wall | Waits on |
|---|---|---|---|---|
| 1. `Idle::Loop` post-locomotion fit *(built)* | 1 (`mork_core` lib) | 0 baked (tiny synth) | `~0.01 s` / `< 0.05 s` | nothing |
| 2. glTF reader, manifest door, foreign play *(built)* | 2 (`mork_core` lib) | 0 baked (tiny synth) | `~0.05 s` / `< 0.05 s` | commit 1 only |
| 3. Standalone `mork-assets ual` + uncompressed bake *(built)* | 2 (`tools/assets`) | 0 (prep only) | `~0.01 s` / `< 0.05 s` | step 3a |
| 4. Second reading + 5-bucket conformance | 1 (`actor_conformance`) | 1 (`~99 KB`, `~10–15 ms`) | `~0.03 s` / `~0.04 s` | commit 3 |
| 5. Combined inventory + explicit skelly list *(built)* | 2 (`mork_core`, `tools/assets`) | 0 | `~0.01 s` / `< 0.05 s` | commit 3 |
| 6. `demo-zombie-own` + consolidated table/LOD tests | 2 (`actor_table`, `actor_lod`) | 2 (`~40–80 ms` each) | `~0.15 s` / `~0.08 s` | commit 4 |
| 3c-1. Real-palette/codec harness + `sim::pack` trace export | 0 (`#[ignore]`) | 0 in default suite | `0.00 s` / `0.00 s` | `origin/main` merged in |
| 3c-2. Piece 1: drawn-way gait, blend, multi-cycle, `place_at_once` *(pushed `7036e7d01`)* | 1 (`mork_core` lib) | 0 extra | `0.013 s` nextest (`< 0.05 s` wall) | 3c-1; horde-session diff review before merge |
| 3c-3. Piece 2: `lowerBody` door, `turn_lower_body`, baked `zombie_1.glb` *(uncompiled `af85a5ef8`)* | 1 (`mork_core` lib) | 0 extra | `~0.01 s` / `< 0.05 s` | Piece 1 |
| 3c-4. Piece 2: smoothed lower-body turn, B1–B4 & verify fixes *(uncompiled)* | 1 (`mork_core` lib) | 0 extra | `~0.01 s` / `< 0.05 s` | 3c-3 |
| **Total (through 3c Piece 2)** | **13 small processes** (`2` in 3c Piece 2) | **3 baked loads** (`0` in 30 existing tests) | **`~0.25–0.45 s` CPU / `~0.10–0.25 s` wall** (`< 0.05 s` in 3c Piece 2) | `origin/main` is at `136 / 158 s` (`22 s` headroom); disproved if `deb19` run `> 158 s` or `> +0.5 s` over baseline |

---

## Steps 4 to 6 (summary)

- **Step 4 — The zombie (faceted shapes):** replace boxes in `art/figures/zombie_1.ts` with faceted shapes (`D-CY5FH4CY3BX7P2ZV`). Named checks added to the bake before step 5:
  1. **Finished-sole foot margins (refined crossings):** repeat the bisected `30 mm` whole-toe contact and mid-swing clearance checks on the **finished sole vertices** (not boxes) and print every margin before accepting them. With `+34 mm` right lift (`+0.95 mm` spare at sub-key `10.47`), the finished `ball_r` sole may sit no more than `0.9 mm` below the box sole plane (or taper upward `>= 8.3°` at a longer toe tip); if the finished foot needs more clearance, raise right lift in `art/figures/zombie_1.ts` (`+38 mm` -> `+4.90 mm`, `+40 mm` -> `+6.88 mm`).
  2. **Collision body vs picture height:** assert collision `height <= 1.49 m` (3 blocks in `server/src/spacing/door.rs`) and report actual walking crown penetration into a `1.50 m` lintel (on boxes `0.17 m`; on UAL mannequin `0.035 m`) for owner judgment in step 6.
  3. **Hand-in-body on posed shapes:** exact triangle/part overlap between hands and thigh/pelvis/spine across strike + walk + flinch + sidestep `<= 10 mm`.
  4. **Derived levels & joints:** visually inspect all LOD levels and close-up (`< 4 m`) face/joints; disproved by open joint gaps or unreadable far LOD outline.
- **Step 5 — The runs:** on a branch based on **`d6ff26ae4` (`task/crowd-at-rest`)** where `zombie_1` names `mork.figures/zombie_1` with step 4's body/eyes, run `crowd-d256-near`, `-night-near`, and `-night-near-lit` on `rob1`, the measured suite run on `deb19`, and re-measure siege/hunt/doorway metrics (shared with the horde's lead before changing `mork.bestiary.ts`). Disproved by any limit in `DESIGN.md` part 6.
- **Step 6 — Owner play and switch:** deploy `demo-zombie-own` on the demo server side by side with the shambler. Owner judges: finished shapes, head clipping under `1.50 m` lintels, doorway turn once Piece 2 lands, and late-start strike pop (`<= 1.21 m`, with `slice/bashing`). On owner approval, switch `zombie_1` in `content/packs/mork.bestiary.ts`, update `core/src/content/actors/tests.rs` and `actor_table.rs` first-mob assumptions, and **delete `demo-zombie-own`**.

---

## Final-forms-only audit

Two parts of step 3 exist only while older skelly figures live beside mork's own:
1. **`demo-zombie-own` preview set (commit 6):** keeps `zombie_1` on the shambler until the owner approves step 4's finished shapes. Without it, `zombie_1` would switch directly once step 4 passes. Removed in step 6.
2. **`Idle::Stance`, `Humanoid::from_json`, and `MobFiles` (commits 1–2):** kept solely for skelly's `bogling`, `gorehorn`, and `shambler` (D-L5Z3CAXLHO5IQNRE). Without them, `Humanoid` would hold one looping idle and one glTF loader. Removed only when those kinds move to glTF later.

Everything else in commits 1–6 and 3c (`3c-1..3c-4`) — `assets/ual.json`, `mork-assets ual`, uncompressed canonical `mork.figures/` + `assets/figures.json`, `art/`, `tools/figures/{bake,poses}.mjs`, `core/src/actors/figure.rs`, `manifest::merge`, `Idle::Loop` with single post-locomotion ground fit, `OverlayFrames::Quat`, `Table::play_attack`, `Table::place_at_once`, multi-cycle `clip_distance`, facing-projected drawn-way mob gait, smoothed walk/idle blend, `extras.mork.lowerBody`, `Humanoid::turn_lower_body`, and smoothed lower-body turn — is the final form for all future models and mods.
