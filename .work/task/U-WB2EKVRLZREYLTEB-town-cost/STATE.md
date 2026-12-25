---
phase: finalize
parent: U-TGB6SMWI4JWUHT5V
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - A town of the drawn buildings, as bare blocks with their rooms, stands in the real client on the reference machine, and its terrain and sky at p99, its quads, pages and uploads are measured from the street and from above
  - 'It is written down what gives way, and by how much, if terrain and sky take more than their 7 ms: the density, the kinds, or how walls are drawn'
---

# task/town-cost

## Purpose
Find out whether a town of buildings with rooms fits the frame, before anybody draws plans, roofs and trim for it. It is the one figure that can overturn all of them.

## Scope
In:
- a trial, never merged: the first five kinds as blocks of today, walls, floors, rooms and stairs, with roofs of whole blocks, set as densely as the buildings' design has a town
- the settings the game ships and the view the budgets are measured in; standing in a street, walking through the middle, and from above
- if it misses: the same town thinner, and with walls drawn more cheaply, to see which gives how much

Out:
- covers, finish, cracks, the new light, plants and crowds: each has its own measurement, and the whole is measured together before buildings are built in earnest
- the plans' format (task/building-plans)

## Context & constraints
- Terrain and sky have 7 ms of the GPU's frame at p99 on the reference machine (D-CBCY4M2MH23FPM7A). Today's measured view takes 4.35 to 4.42 and the shipped one 6.72.
- **Disproof (written before measuring):**
  - **Measured settings** (`content/measured/reference-machine.ts`: 128 m H / 48 m V, coarse rings at 48 m and 96 m, 1280×720 unsynced): if terrain and sky (`gpu-terrain`) exceed **7.0 ms at p99** at any viewpoint on the reference machine, a town as drawn does not fit.
  - **Shipped settings** (`content/local/view_distance.ts`: 128 m H / 96 m V, coarse rings at 72 m and 96 m, 1280×720 unsynced): the same **7.0 ms p99** disproof bound, reported apart from the measured settings.
  - Staying under 7.0 ms says only that bare blocks fit: cracks, new light, wall finish and plants want room in the same 7.0 ms.
- The shelf's `building-kinds/plans.rs` lays the kinds as voxels. Its town has 69 buildings and not 72, and its figure of 151,584 faces counts whole buildings by their middles.
- The ground may be flat: what is asked is the cost of the buildings.
- All four variants (`full` 72 buildings, `flat` empty ground, `half` 36 buildings, `ext48` full town with rooms only within 48 m) are switched in content in one build (L-FXJDTYU3CTE6LPPL). Viewpoints: `street-day`, `street-night`, `walk` (runner's pace 5 m/s through the core), `roof` (tall `block_5` flat roof), `outside` (whole town in view). Each static shot measures over a `measure` window (`view_distance_resident == view_distance_meshed == view_distance_chunks` at open and close); `walk` waits on `--settle` (near + coarse meshed and live replay) before clearing timings and walking.

## Next
Run and answered: a town of bare blocks fits. The outcome stands in slice/buildings, DESIGN.md, section 5. The branch trial/town-cost stays as the town that later trials build on, and is never merged.

## Evidence
- **Branch & commits** (`trial/town-cost`, never merged):
  - `592609d86` Record disproof criterion for task/town-cost
  - `9c3de09a1` Add trial town worldgen variants and exterior-only meshing beyond 48 m
  - `698af1a90` Add town-cost metrics, 40 trial content sets, and deployable runner
  - `12eb2ab4f` Keep windows intact in ext48 coarse cells and start walk after settle
- **Town geometry & variants (one build, content-switched via `worldgen.json` `town`)**:
  - `full`: 72 non-overlapping buildings within 128 m of `(0, 0)` (8 kinds from `plans.rs`: `block_5`, `block_4`, `block_3` in the core, `shop`, `house_2`, `house_1`, `barn`, `hut` in the outer rings), flat plateau (`y = -1`, feet at `0.0 m`), >= 8 m walkable streets, open doorways, glass windows, stepped whole-block pitched roofs, normal world beyond the blend ring with plot buildings suppressed inside.
  - `flat`: identical flat plateau and street grid with zero buildings (control).
  - `half`: 36 buildings (checkerboard half of every kind, keeping `(0, 0)` `block_5` for `roof`).
  - `ext48`: all 72 buildings; rooms meshed within 48 m (6 chunks Chebyshev), while chunks beyond 48 m seal interior air below roof/top columns before lighting and meshing (keeping exterior walls and glass windows intact across L0/L1/L2).
- **Whole-loading proof**:
  - Static views (`street-day`, `street-night`, `roof`, `outside`): `frame-unsynced` measures inside a `measure` window (`warmup_ms: 3000`, `window_ms: 10000`, `least_frames: 600`) that only opens once `view_distance_resident == view_distance_meshed == view_distance_chunks`; every run logged `view 14157/14157/14157` (`m`) and `27225/27225/27225` (`s`) at both open and close, and PNG capture is deferred to window close.
  - `walk` (`town-walk 600`): spawns at `(0, -68 m)`, holds stationary during `--settle` (`settling walk moving: 0.000 m`) until `settle_view_settled` (`near 2197/2197` in `m`, `6859/6859` in `s`, and coarse meshed), resets timings, then walks `99.6–100.0 m` (`-68 m` to `+32 m`) north down Main Avenue at `5 m/s` (`corrected 0`, `stalls 0`, `holes 0`, full `view` resident/meshed throughout).
- **On the reference machine** (rob1, 2026-12-25, 6c56911e3, performance governor, `mise run deploy U-WB2EKVRLZREYLTEB town-cost`, 40 runs in 18 min, exit 0). Terrain and sky, `gpu-terrain` in ms at p99, against 7.0. By day and by night they are alike within 0.05:

  | | Measured: full | half | rooms within 48 m | no buildings | Shipped: full | half | rooms within 48 m | no buildings |
  |---|---|---|---|---|---|---|---|---|
  | Street | 2.12 | 1.69 | 1.94 | 1.11 | 2.69 | 2.11 | 2.16 | 1.33 |
  | Walk through the middle | 3.58 | 2.78 | 3.42 | 1.60 | **3.97** | 3.14 | 3.71 | 1.82 |
  | Tall roof | 1.84 | 1.58 | 1.81 | 1.26 | 2.14 | 1.84 | 2.03 | 1.50 |
  | From outside and above | 1.96 | 1.50 | 1.68 | 1.05 | 2.48 | 1.89 | 2.03 | 1.31 |

  The whole GPU frame is at most 5.57 of 14, the main thread at most 1.44 of 8, both on the shipped walk. Peaks there: 115,268 quads, 7,254 runs, 7,531 pages with none refused. The worst tick's upload is 369,264 bytes, with rooms within 48 m.
- **Local hardware-independent counts** (`gpc21`, `MORK_SOFTWARE_RENDER=1`; times not judged here; `out_of_pages = 0` in all 40 runs; `street-night` counts match `street-day` identically in all variants):

  Measured settings (`m`: 128 m H / 48 m V, coarse 48/96 m; `14,157` chunks):

  | Viewpoint | Variant | Quads (peak) | Runs (peak) | Pages (peak) | Walk upload worst tick | Walk net worst tick (tx/rx) | Levels drawn (runs/quads @ Chebyshev dist) |
  |---|---|---|---|---|---|---|---|
  | `street-day` | `full` | 80,167 | 5,044 | 4,630 | 0 | 346 / 1,854 B | L0 3193r/50757q@8-48m, L1 1582r/25266q@56-96m, L2 269r/4144q@104-128m |
  | `street-day` | `flat` | 26,416 | 1,651 | 2,562 | 0 | 183 / 438 B | L0 928r/14848q@8-48m, L1 580r/9280q@56-96m, L2 143r/2288q@104-128m |
  | `street-day` | `half` | 52,884 | 3,322 | 3,578 | 0 | 237 / 1,791 B | L0 2031r/32332q@8-48m, L1 1085r/17343q@56-96m, L2 206r/3209q@104-128m |
  | `street-day` | `ext48` | 67,785 | 4,337 | 3,798 | 0 | 236 / 1,133 B | L0 3193r/50757q@8-48m, L1 897r/13422q@56-96m, L2 247r/3606q@104-128m |
  | `walk` | `full` | 39,186 (85,590) | 2,495 (5,386) | 4,498 (5,361) | 382,592 B (488 p) | 5,053 / 6,997 B | end: L0 1498r/23704q@0-40m, L1 689r/10996q@40-88m, L2 308r/4486q@88-128m |
  | `walk` | `flat` | 22,790 (27,616) | 1,452 (1,726) | 1,715 (2,929) | 65,856 B (84 p) | 5,325 / 9,128 B | end: L0 640r/10240q@8-40m, L1 504r/8064q@40-88m, L2 308r/4486q@88-128m |
  | `walk` | `half` | 31,010 (55,587) | 1,975 (3,494) | 3,110 (4,124) | 207,760 B (265 p) | 4,401 / 7,251 B | end: L0 1040r/16510q@8-40m, L1 611r/9758q@40-88m, L2 308r/4486q@88-128m |
  | `walk` | `ext48` | 37,213 (79,685) | 2,387 (5,066) | 4,306 (4,569) | 372,400 B (475 p) | 4,355 / 8,090 B | end: L0 1482r/23448q@0-40m, L1 597r/9279q@40-88m, L2 308r/4486q@88-128m |
  | `roof` | `full` | 53,264 | 3,354 | 4,520 | 0 | 202 / 1,504 B | L0 2349r/37224q@8-48m, L1 862r/13752q@56-96m, L2 143r/2288q@104-128m |
  | `roof` | `flat` | 26,672 | 1,667 | 1,596 | 0 | 200 / 1,452 B | L0 928r/14848q@24-48m, L1 596r/9536q@56-96m, L2 143r/2288q@104-128m |
  | `roof` | `half` | 42,288 | 2,659 | 3,066 | 0 | 223 / 812 B | L0 1780r/28252q@8-48m, L1 736r/11748q@56-96m, L2 143r/2288q@104-128m |
  | `roof` | `ext48` | 50,976 | 3,233 | 4,340 | 0 | 237 / 1,508 B | L0 2349r/37224q@8-48m, L1 741r/11464q@56-96m, L2 143r/2288q@104-128m |
  | `outside` | `full` | 55,897 | 3,546 | 4,159 | 0 | 237 / 1,509 B | L0 1683r/26485q@24-48m, L1 1592r/25287q@56-96m, L2 271r/4125q@104-128m |
  | `outside` | `flat` | 25,344 | 1,584 | 3,184 | 0 | 306 / 1,910 B | L0 880r/14080q@40-48m, L1 612r/9792q@56-96m, L2 92r/1472q@104-128m |
  | `outside` | `half` | 39,927 | 2,520 | 3,639 | 0 | 236 / 1,076 B | L0 1213r/19227q@24-48m, L1 1102r/17545q@56-96m, L2 205r/3155q@104-128m |
  | `outside` | `ext48` | 45,073 | 2,938 | 3,445 | 0 | 262 / 1,854 B | L0 1683r/26485q@24-48m, L1 1018r/15301q@56-96m, L2 237r/3287q@104-128m |

  Shipped settings (`s`: 128 m H / 96 m V, coarse 72/96 m; `27,225` chunks):

  | Viewpoint | Variant | Quads (peak) | Runs (peak) | Pages (peak) | Walk upload worst tick | Walk net worst tick (tx/rx) | Levels drawn (runs/quads @ Chebyshev dist) |
  |---|---|---|---|---|---|---|---|
  | `street-day` | `full` | 119,920 | 7,556 | 6,639 | 0 | 336 / 2,261 B | L0 6578r/104450q@8-72m, L1 709r/11326q@80-96m, L2 269r/4144q@104-128m |
  | `street-day` | `flat` | 38,128 | 2,383 | 3,650 | 0 | 220 / 1,147 B | L0 1904r/30464q@8-72m, L1 336r/5376q@80-96m, L2 143r/2288q@104-128m |
  | `street-day` | `half` | 78,623 | 4,944 | 5,118 | 0 | 273 / 1,566 B | L0 4212r/67004q@8-72m, L1 526r/8410q@80-96m, L2 206r/3209q@104-128m |
  | `street-day` | `ext48` | 83,472 | 5,295 | 4,662 | 0 | 237 / 1,452 B | L0 4578r/72708q@8-72m, L1 470r/7158q@80-96m, L2 247r/3606q@104-128m |
  | `walk` | `full` | 56,760 (113,093) | 3,604 (7,131) | 5,967 (7,531) | 325,360 B (415 p) | 4,885 / 7,681 B | end: L0 3000r/47538q@0-64m, L1 296r/4736q@72-88m, L2 308r/4486q@96-128m |
  | `walk` | `flat` | 32,966 (39,712) | 2,088 (2,482) | 2,291 (4,223) | 82,320 B (105 p) | 6,653 / 12,103 B | end: L0 1472r/23552q@8-64m, L1 292r/4672q@64-88m, L2 308r/4486q@88-128m |
  | `walk` | `half` | 44,897 (76,162) | 2,849 (4,792) | 4,124 (5,851) | 232,064 B (296 p) | 6,080 / 8,386 B | end: L0 2245r/35675q@8-64m, L1 296r/4736q@72-88m, L2 308r/4486q@96-128m |
  | `walk` | `ext48` | 49,792 (87,332) | 3,175 (5,532) | 5,194 (5,444) | 403,760 B (515 p) | 5,197 / 8,796 B | end: L0 2538r/40022q@0-64m, L1 292r/4672q@64-88m, L2 308r/4486q@88-128m |
  | `roof` | `full` | 72,263 | 4,559 | 5,855 | 0 | 200 / 809 B | L0 4011r/63511q@8-72m, L1 405r/6464q@80-96m, L2 143r/2288q@104-128m |
  | `roof` | `flat` | 38,960 | 2,435 | 2,172 | 0 | 236 / 1,482 B | L0 1952r/31232q@24-72m, L1 340r/5440q@80-96m, L2 143r/2288q@104-128m |
  | `roof` | `half` | 57,799 | 3,637 | 4,006 | 0 | 237 / 1,426 B | L0 3114r/49443q@8-72m, L1 380r/6068q@80-96m, L2 143r/2288q@104-128m |
  | `roof` | `ext48` | 65,640 | 4,158 | 5,176 | 0 | 236 / 1,133 B | L0 3644r/57480q@8-72m, L1 371r/5872q@80-96m, L2 143r/2288q@104-128m |
  | `outside` | `full` | 84,702 | 5,364 | 6,933 | 0 | 303 / 1,854 B | L0 4168r/65876q@24-72m, L1 925r/14701q@80-96m, L2 271r/4125q@104-128m |
  | `outside` | `flat` | 38,592 | 2,412 | 5,463 | 0 | 200 / 783 B | L0 1984r/31744q@40-72m, L1 336r/5376q@80-96m, L2 92r/1472q@104-128m |
  | `outside` | `half` | 60,260 | 3,799 | 6,146 | 0 | 235 / 1,802 B | L0 2947r/46787q@24-72m, L1 647r/10318q@80-96m, L2 205r/3155q@104-128m |
  | `outside` | `ext48` | 62,896 | 4,042 | 4,389 | 0 | 257 / 1,514 B | L0 3233r/51031q@24-72m, L1 572r/8578q@80-96m, L2 237r/3287q@104-128m |

- **Pictures**: 40 PNGs saved to `/opt/coding/share/mork/town-cost/` as `{measured,shipped}-{full,flat,half,ext48}-{street-day,street-night,walk,roof,outside}.png` and visually inspected. Clean bare-block geometry, walkable avenues, crisp windows preserved in `ext48` coarse cells, no wall holes or floating blocks; minor expected stepping on diagonal pitched roofs and coarse L1/L2 silhouettes past 48/72 m.
- **How the trial differs from a real town (bias)**:
  - *Too cheap* (real town dearer): bare blocks only (no trim, cracks, props, interior clutter, plants, or decals); flat plateau (no hillsides/terraced steps); zero actors/mobs/dynamic lights/beams at night; uniform walls merge well; `glass` is opaque (no alpha/translucency).
  - *Too dear* (real town cheaper): orthogonal avenue grid gives long unbroken core sightlines; all rooms within 48 m (and all rooms in `full`) are meshed and submitted without portal/occlusion culling (`ext48` cuts `street-day` quads by 15% in `m` / 30% in `s`, at a modest walk remesh upload rise from 325 KB to 404 KB/tick in `s`).
- **Tests**: Town tests pass (`full_town_has_72_non_overlapping_buildings_within_128m_and_half_has_36`, `every_ladder_in_the_town_backs_onto_a_solid_wall`, `town_is_deterministic_across_chunk_order_and_paths`, `exterior_only_seals_building_rooms_and_keeps_outer_shell`). Client C unit tests pass (`16,830` checks, `0` failed); `scripts/content.sh` (`110` sets), `scripts/fixtures.sh`, and the full Rust workspace suite (including `c_api`, `actor_conformance`, `actor_table`, `first_person`, and `allocation` under `cargo nextest` isolation) pass with **0 failing product tests** (`worldgen.town.mode = 0` keeps the default world untouched).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: a town of plain walls costs less than the hills, and a walk more than its runs tell (L-DGMFRUBAOGZIK6KN)
- [x] perf: the town timed bare, on flat ground, at both views; not done: with trim, cracks, the new light, plants or a crowd, nor at a town's edge with hills behind it, which are measured together before buildings are built in earnest (slice/buildings)
