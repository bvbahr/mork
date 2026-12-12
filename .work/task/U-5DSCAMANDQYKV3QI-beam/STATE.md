---
phase: finalize
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'measured first: the per-pixel walk of a beam through its box, on the reference machine from the night viewpoints, its GPU time per beam with the own beam and with the most beams a test set carries; if walk-all misses the reference machine''s share (D-CBCY4M2MH23FPM7A) the call goes back to the owner with the numbers before the rest is built'
  - 'the cone tests pass: the walk in the box equal to the sim''s; turning in place, moving within a voxel, crossing voxels and chunks, late completion'
  - 'the cone job''s input tests pass: missing chunks and columns, contention with streaming'
  - '`the_flashlight_wielded_is_seen_by_every_client` passes'
  - the GPU never-darker check passes over night shots with the flashlight, own and watched, on near and coarse terrain
  - CI green on both jobs
  - 'perf: the occlusion''s GPU time per beam with the own beam and the most beams a test set carries; the beams'' boxes'' bytes and their upload a frame; the cone''s sim query in `bench`'
---

# task/beam

## Purpose
The flashlight, the slice's second carried light (slice/night criterion 4): a cone light in the core's sim light
model, wielded from the spawn kit's second slot, drawn by every client and never through a wall (the owner's
cone-shadows = walk-all, 2026-12-10).

## Scope
In: PLAN.md task 6. First the measurement of the per-pixel walk on the reference machine; then the cone light in
`core/src/world/light.rs` and `perceived`, the beam's pose and its opacity box built by cone jobs, `LightShape::Cone`
and its refusals, the flashlight in `mork.light-sources` and the spawn kit's second slot, cone lights in
`MorkLightSlots`, the beam drawn in `terrain.c` and `actors_render.c`, walked per pixel through its box.
Out: the night frame run and its budget judgement (task 7); D-ZS43UVPNS5JBWJAV's amendment, which is the lead's from
what this task measures; perception (slice 12).

## Context & constraints
slice/night DESIGN.md part 4 (the model, the pose and box, the cone job's inputs, cone-shadows), Storage and API, Risks
("the per-pixel walk's cost"). The owner's cone-shadows answer is walk-all, its cost measured first: a miss of the
reference machine's share (terrain and its shadows 7 ms, GPU 14 ms at p99) returns the call with the numbers. Measured
runs go through `mise run deploy`; the reference machine's numbers only (D-RU5OXNOXJ2EKDEIZ).

## Next
Ready for the lead to merge and close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
### Final review fixes

- [CI 49022812562](https://github.com/bvbahr/mork/actions/runs/49022812562) passed on b364edf0:
  linux (check 53 s, suite 142 s, 956 Rust passes, 11 skipped, scenarios), windows and windows-run.
  Crowd 40.1/42.0 s (main 35.6), viewer 11.8/19.8 s (main 9.8). The extended chunk-release test
  and round validation appear as new names at 0.1 and 0.0 s; no new server tests.
- `mise run check` passed (28 s), then `mise run test` passed (131 s unmeasured, 956 Rust passes,
  11 skipped, 1,491 C unit checks on Linux and ASan). Rechecked after restoring pre-probe source capacity:
  all stages passed but over time twice (69/66 s), then passed in 52 s. No limit changes.
- [Software night shots and check lines](http://10.11.1.21:8765/_/s/sg6h4wn54o): all four `scripts/glow.sh`
  runs passed, corner and side, zero darker, worst 0.000 levels. `glow-beam-own-coarse` seats no other
  player and requires coarse-beamed pixels: 650/33,395 of 82,481/70,791 beamed. Watched coarse judged
  650/33,395 of 82,535/70,787. Ordinary own and watched judged 81,861/49,750 and 81,849/49,744 beamed.
- `core/src/replica.rs` exercises withdrawal with a box outstanding, release of a pinned chunk while away,
  re-wield in the same voxel before delivery, and settlement only after a replacement. Two earlier slots in the
  same chunk compete with the player's beam for both jobs; the player takes the first.
- `tools/harness/src/trial/plan.rs` rejects nonpositive, fractional, text and null limits for either round KPI. Limits unchanged.
- Removed the count runs, shader wrappers, counters, replay and duplicate pipelines. The ordinary shader's
  walk and light text are unchanged; `beam-exposure` still measures listed and published counts by GPU frame.

### Criteria after the owner’s ruling, 2026-12-12

- Measured first — met. The night-view probe below (0/1/7, two rounds) cost 3.3–3.6 ms terrain p99 for
  one beam and about 4 ms apiece for seven overlapping. The miss went to the owner before the real-box work
  (2026-12-11-beam sheet; see Log). That synthetic overlap is not the shipped eight-seat workload.
- Local verification — `mise run check` passed (18/60 s), then `mise run test` passed (unmeasured, 149 s;
  956 Rust passes, 11 skipped). JUnit confirms both round tests, including the misspelt run and invalid counts.
- Cone — met. All 17 `world::cone` cases passed, including box versus world and shader transcription versus sim.
  Replica tests passed for turning, moving within and across voxels, crossing chunks and dropping a late box.
- Job inputs — met. Replica cases passed for a pending chunk and column tops, releasing a chunk under a job
  and streaming replacements under every outstanding cone job (`core/src/replica.rs`).
- Flashlight — met. `server/tests/night.rs`’s `every_client_sees_a_change_of_hand` passed, including its call
  to `the_flashlight_wielded_is_seen_by_every_client`.
- Never darker — met locally. `MORK_SOFTWARE_RENDER=1 mise x -- scripts/glow.sh <set>` passed on all three sets,
  both corner and side, zero darker and worst 0.000 levels throughout. Watched `glow-beam` judged 81,860/49,735
  beamed pixels, `glow-beam-own` 81,872/49,741, `glow-beam-coarse` 82,518/70,791 including 650/33,395
  coarse-beamed. Software rendering checks correctness only.
- [x] CI — met. [49018610084](https://github.com/bvbahr/mork/actions/runs/49018610084) on ef328460 passed
  linux, windows and windows-run (viewer 15.4/19.8 s, crowd 34.6/42.0 s). This predates the final review fixes.
  Earlier [49016429751](https://github.com/bvbahr/mork/actions/runs/49016429751) on 0058ac6b passed Linux
  (check 39 s, 956 Rust passes, suite 123 s, scenarios; `mork-server::world viewer` 15.7 s against 19.8 s,
  main comparison 16.5 s). Windows rejected unused GL-only `COUNTER_BYTES`; `windows-run` was skipped.
  Moved the constant inside the GL guard. Local `mise run build-windows` passed, then check passed every
  stage but exceeded its time (65/60 s), `mise run test` passed (956 Rust passes, unmeasured 193 s) and
  the check retry passed (40/60 s).
- [x] Performance — met. Approved limits met for `frame-beams` (both rounds below). Earlier ordinary 4D/10D/13D/17D
  had tighter third-fastest margins of 0.961/1.401 ms. Own beam held the ordinary terrain share in four valid
  runs. The engineering split found terrain p99 contrasts of ~2.27 ms for the own walk and ~14.59 ms for
  remote walks together, not a per-beam timer: neither overlap nor the number listed was held fixed.
  `cone_query::bench` on the reference machine: box 144/152 ns, world 183/193 ns per point (p50/p99 of
  batch averages), build 2.59/2.63 ms. `beams_upload` copies 75,248 bytes per changed live box (0 if none,
  601,984 if all eight change); two aligned 75,264-byte buffers per slot in the session. See the soft-edge
  comparison for aggregate upload spans and the split below for the boxes alone and occlusion per beam.

### Occlusion and box transfer split, reference machine, 2026-12-12

[Numeric logs and reduction](http://10.11.1.21:8765/_/s/nqk2vko2vb), clean diagnostic 16c267c2b8.
`mise run deploy U-5DSCAMANDQYKV3QI frame-beam` then `mise run deploy U-5DSCAMANDQYKV3QI frame-beams`
until a valid visit carried eight. `python3 split.py 1 own.txt` and `python3 split.py 8 many6.txt` in the
linked folder reproduce the rows. Both exit 0, other CPU 0.4% each. Many visits 1/2 peaked at 7/6; 3–5
missed near-meshed (excluded, including visit 4 with eight). No change to acceptance runs or limits.

The ordinary terrain and actor pipelines alternated with forced-clear controls in walk/clear/clear/walk
blocks. Only complete blocks with both spans timed and exactly N published and listed throughout count
for this contrast. Pair each walk with its adjacent control in that block. Times in ms; walk and clear
are means of terrain + actors per frame. Divide each paired difference by N before taking statistics.

| N | pairs | walk | clear | terrain/beam mean | actors/beam mean | combined/beam mean / median / p99 |
|---|---:|---:|---:|---:|---:|---:|
| 1 own | 1,200 | 6.899 | 5.560 | 1.315 | 0.025 | 1.339 / 1.237 / 1.822 |
| 8 | 896 | 11.582 | 5.233 | 0.786 | 0.007 | 0.794 / 0.656 / 2.163 |

This estimates average occlusion cost per listed beam, not a marginal eighth beam or an instruction timer.
Adjacent views, overlap, shader compilation and lit pixels can differ; forced clear makes invalid pictures.
The diagnostic is not a budget run. The two visits had 2,406/1,797 timed draws at the requested exposure.

`beams_upload` alone: wall time and nested GPU timestamps around the staging writes and copies, not the
core call, slot bookkeeping or uniforms. Intervals can overlap; do not add them. All changed frames had
GPU results. Include zero for every frame without a copy, even the first and last four without draw times.
In µs, CPU/GPU respectively; p99 is nearest rank. No frame changed more than two live boxes.

| visit | frames | mean/frame | p99/frame | one box: frames, mean | two boxes: frames, mean |
|---|---:|---:|---:|---:|---:|
| own | 2,646 | 0.136/0.245 | 0/0 | 14, 25.71/46.22 | — |
| many6 | 2,125 | 1.828/2.399 | 47.17/52.00 | 84, 33.69/43.01 | 18, 58.57/82.49 |

Removed the extra timestamps, per-frame logging and control pipelines after measurement: the split changes
pictures and scheduling and is useful only for attribution. No permanent build or timing overhead.
After removal `mise run check` passed (20/60 s), then `mise run test` passed (956 Rust passes, 11 skipped;
103 s unmeasured). `git diff ef328460` outside the unit record was empty.

### Approved limits for `frame-beams` alone, reference machine, 2026-12-12

[Proposal](http://10.11.1.21:8765/_/s/q5raqernnc) after the owner's accept-slower. Ordinary walk-all,
`mise run deploy U-5DSCAMANDQYKV3QI frame-beams`, clean f7192b1ca3, 18:49:11–19:09:43 UTC. First eight
valid visits, in order, exclusive lock, AMD VERDE, unsynced, no warm-up discarded or exposure filter. All
listed below exited 0 with near-meshed. Attempt 2 has a transcript but disk exhaustion prevented full log and stamp retrieval (exit 1; excluded, replaced). Listed = published = beams in both p99 tails. Times in ms, upper
bucket for percentiles except where a range is shown. N counts wall intervals, not GPU queries.

| id | other CPU | listed | terrain p99 | GPU p99 | N | wall mean | wall p95 | wall p99 | wall max | >16.7 ms | >33.3 ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.3% | 4 | 8.559 | 11.391 | 2339 | 8.799 | 12.927 | 15.999 | 96.368 | >0–1% | >0–1% |
| 3 | 0.3% | 8 | 19.711 | 22.527 | 1687 | 12.242 | 21.759 | 24.831 | 122.673 | >5–50% | >0–1% |
| 4 | 0.4% | 4 | 8.703 | 11.519 | 2363 | 8.621 | 12.543 | 15.359 | 97.614 | >0–1% | >0–1% |
| 5 | 0.4% | 8 | 23.039 | 25.855 | 1691 | 12.208 | 22.527 | 27.647 | 104.048 | >5–50% | >0–1% |
| 6 | 0.3% | 6 | 14.719 | 17.663 | 1876 | 10.803 | 16.383 | 19.967 | 112.940 | >1–5% | >0–1% |
| 7 | 0.4% | 5 | 10.111 | 12.927 | 2150 | 9.573 | 14.079 | 16.640–16.895 | 82.092 | >0–5% | >0–1% |
| 8 | 0.5% | 7 | 24.575 | 27.391 | 1722 | 11.976 | 23.551 | 28.415 | 92.593 | >5–50% | >0–1% |
| 9 | 0.5% | 7 | 17.650 | 20.223 | 1665 | 12.279 | 19.711 | 22.783 | 101.171 | >5–50% | >0–1% |

Wall shares bounded, not exact: deploy returns `frame-interval` summaries, not rows. Nearest rank
(`core/src/metrics.rs#percentile_of`); e.g. median below and p95 above 16.7 means >5% and ≤50% over.
All medians below, all maxima above 33.3. Visit 7's p99 straddles 16.7.

[Approved](http://10.11.1.21:8765/_/s/dmzpv7qsxm) after [review](http://10.11.1.21:8765/_/s/cvqaoc4jch): **24 ms terrain / 27 ms whole GPU p99**, each in ≥3 of 4 valid visits. Covers both eight-listed
tails and earlier 23.807/26.623, allowing about 3 ms beyond terrain as seen in slow visits. Old 7/14:
0/8 and 3/8. Approved: both 4/4 then 3/4. Third-fastest 19.711/22.527 then 17.650/20.223, margins
4.289/4.473 then 6.350/6.777 ms. GPU at 27 ms implies ~37 fps at that cost, not average or guaranteed
display rate; terrain is included. Visit 8 exceeds by 0.575/0.391 ms. Terrain spans 8.559–24.575, GPU
11.391–27.391; even seven listed differs by 6.925 ms terrain. Listing is not overlap. The visit includes
warm-up and 232–367 zero-listed frames; no settled-only claim. Earlier first visits sometimes lacked
`connect-to-near-meshed`; builders can prevent completion. Keep gate misses as diagnostics and replace.

Scope: `DESIGN.md` “How it is measured” is a manual rule, not `scripts/frames.sh#frames_gates`.
D-CBCY4M2MH23FPM7A and `tools/harness/trials.json` name the exception. `Plan::parse` validates the round;
`Plan::budget_for` selects by exact run name, not shared `frame-eyes` content. No change to global targets,
trial judgements or single-visit scenarios. Engineering comparisons below report against the original shares.

### Engineering round: exact paired read, reference machine, 2026-12-12

Clean 9d84777ee3, 17:59:59–18:09:59 UTC, [logs](http://10.11.1.21:8765/_/s/hd3qy46yqb), same deploy,
units and exposure keys as the split below. D ordinary, E `MORK_BEAM_COST=pair`, marked in E only. All
valid, exit 0, no retries. Every deployment in both rounds held the lock exclusively. The separate
[software replay](http://10.11.1.21:8765/_/s/kq4ikdz4gb) with `MORK_BEAM_IDENTITY=1` compared E against D:
`glow-beam`, `glow-beam-own`, `glow-beam-coarse`, both viewpoints, original, four colours, eight and full
capacity. 24 byte-identical pairs, all six originals zero darker; coarse-beamed 650 and 33,395 on the last set.

| id | other CPU | terrain mean | terrain p99 | GPU p99 | all | terrain tail | GPU tail |
|---|---:|---:|---:|---:|---|---|---|
| 18D | 0.3% | 8813 | 20735 | 24063 | 31 0 183 1 81 1 5 13 1345 | 8:17 | 8:17 |
| 19E | 0.5% | 7233 | 13951 | 16895 | 277 1 79 1 10 2 1526 0 0 | 6:19 | 0:1 6:18 |
| 20E | 0.5% | 8158 | 22783 | 25599 | 32 0 162 0 111 64 390 987 0 | 7:18 | 7:18 |
| 21D | 0.6% | 6645 | 14207 | 17151 | 248 0 88 2 13 1 1647 0 0 | 6:20 | 6:20 |
| 22E | 0.3% | 8757 | 22271 | 25343 | 41 0 185 1 91 22 0 507 835 | 8:17 | 8:17 |
| 23D | 0.3% | 8697 | 20223 | 23551 | 33 0 160 0 69 0 4 1 1413 | 8:17 | 8:17 |
| 24D | 0.6% | 6999 | 11135 | 13951 | 259 1 72 0 25 1613 0 0 0 | 5:20 | 5:20 |
| 25E | 0.4% | 9621 | 22015 | 24831 | 39 0 143 0 74 0 9 0 1287 | 8:16 | 8:16 |

D terrain/GPU pass counts 0/4 and 1/4; E 0/4 both. Median p99s D 17.215/20.351 ms, E 22.143/25.087.
Unequal exposure, not a measured penalty attributable to the read alone; even with eight listed in the terrain
tail, E 22.015–22.271 vs D 20.223–20.735. No demonstrated saving. Removed trial and all cost switches;
code identical to 4d351b44. [Final check](http://10.11.1.21:8765/_/s/un2xsyzyga) passed all stages in 51/60 s.

### Engineering round: separating costs, reference machine, 2026-12-12

[Logs](http://10.11.1.21:8765/_/s/hd3qy46yqb), `mise run deploy U-5DSCAMANDQYKV3QI frame-beams`, clean
1365c6249b, 17:15:54–17:56:29 UTC. A supplies zero beams after recording exposure, B forces every walk
clear, C forces only remote walks clear, D ordinary walk-all. Both shaders; A–C invalid pictures, marked in
the client logs and removed. No count probe or replay. Times in µs (upper bucket for p99), published = listed,
all = frames at 0–8 beams; tails = beams:frames including the nearest-rank p99. All valid except 7D (exit 1,
missing near-meshed; diagnostic only, repeated as 17D). No exposure filter.

| id | other CPU | terrain mean | terrain p99 | GPU p99 | all | terrain tail | GPU tail |
|---|---:|---:|---:|---:|---|---|---|
| 1A | 0.6% | 2216 | 3263 | 6079 | 240 1 124 1 48 16 64 82 3034 | 8:37 | 0:2 8:35 |
| 2B | 0.4% | 3522 | 4927 | 7679 | 224 1 120 0 15 1 2510 0 0 | 6:29 | 0:1 6:28 |
| 3C | 0.5% | 4977 | 7356 | 10111 | 214 0 133 24 17 26 0 2008 0 | 7:25 | 7:25 |
| 4D | 0.5% | 6472 | 12159 | 14847 | 282 0 68 1 12 0 1669 0 0 | 6:21 | 6:21 |
| 5B | 0.4% | 3847 | 5951 | 8703 | 250 0 112 1 29 3 31 205 2160 | 8:28 | 2:1 6:1 8:26 |
| 6A | 0.6% | 2357 | 3487 | 6207 | 272 1 67 1 20 0 18 3085 0 | 7:35 | 7:35 |
| 7D excluded | — | 4910 | 6911 | 9855 | 305 0 102 1997 0 0 0 0 0 | 3:24 | 3:24 |
| 8C | 0.3% | 3981 | 5183 | 8319 | 233 1 93 2358 2 1 3 1 22 | 3:3 4:2 5:1 6:3 7:1 8:18 | 3:3 4:2 5:1 6:3 7:1 8:18 |
| 9C | 0.5% | 4605 | 7231 | 9983 | 31 0 236 1 127 38 251 1851 0 | 7:26 | 7:26 |
| 10D | 0.3% | 9164 | 23807 | 26623 | 33 0 196 1 62 2 1 14 1299 | 8:17 | 8:17 |
| 11A | 0.6% | 2175 | 3231 | 5951 | 32 0 305 3 103 1 4 1 3188 | 8:37 | 8:37 |
| 12B | 0.4% | 3245 | 5119 | 8063 | 265 0 161 12 5 59 2437 1 116 | 7:1 8:30 | 6:2 7:1 8:28 |
| 13D | 0.3% | 7793 | 23039 | 25599 | 273 0 91 5 2 11 664 772 0 | 7:19 | 7:19 |
| 14C | 0.8% | 5435 | 8319 | 11120 | 273 1 93 0 24 6 7 117 1731 | 8:23 | 8:23 |
| 15B | 0.5% | 3329 | 4671 | 7423 | 39 0 192 0 142 6 8 20 2600 | 8:31 | 8:31 |
| 16A | 0.5% | 2256 | 3455 | 6207 | 41 0 250 2 121 20 1 2972 0 | 7:35 | 7:35 |
| 17D | 0.3% | 7657 | 20735 | 23807 | 38 0 152 1 87 9 9 1540 0 | 7:19 | 7:19 |

Median terrain p99 A/B/C/D: 3.359/5.023/7.294/21.887 ms. Contrasts, not additive component timings:
visits, overlap, shader code and pictures differ. A still draws the visible runs, shades sky, block and any
carried point light, faces, occlusion, albedo and fog (`terrain.c`); earlier vertex sensitivity
(L-GD2FKL5WRNUN7H5R) predates runs. No new geometry saving established at the fixed view and coarse distances.
B−A ~1.66 ms includes all candidate arithmetic and shading. A tighter view cull previously rejected at most
2.6% in slow groups; even eliminating this entire contrast would not cover D's miss. C−B ~2.27 ms with the
own walk; C itself fits terrain only 1/4. D−C ~14.59 ms with remote walks; 0/4 D in either budget. Target
the shared walk: the coarse bit is exactly whether either word of the 4³ block is nonzero (`OpacityBoxWriter::finish`'s
coarse fill in `core/src/world/cone.rs`). Read both adjacent words up front, select by the same y bit, trading
extra bytes on empty blocks for no conditional second read. Leave crossings and lighting untouched.

### Remote-clear cost ceiling, reference machine, 2026-12-12

`mise run deploy U-5DSCAMANDQYKV3QI frame-beams`, 16:40:21–16:51:09 UTC. Both arms clean 395ccaea2a:
A ordinary walk-all, B built with `MORK_BEAM_REMOTE_CLEAR=1`. Verified the `beam-probe: remote-clear` marker
only in B. The one-based list index matched the slot's actor to the player, zero for none. Terrain and actors
short-circuited only the remote `beam_clear` call; own occlusion, candidate tests and lighting stayed. No count
probe or replay. Deliberately wrong picture, switch removed after measurement; code back to 91089eb6.
`mise run check` passed every stage after removal, 48 s of 60.

Local ids in order; build-host scratch `U-5DSCAMANDQYKV3QI-clear-<id>/logs/`. All held the lock exclusively,
near-meshed present, none excluded or retried. Unfiltered µs, p99 upper bucket. Published = listed throughout;
all = frame counts at 0/0 through 8/8; tails = pair:count (8:18 means eighteen 8/8 samples), including the
nearest-rank p99, none truncated.

| id | exit | other CPU | terrain mean | terrain p99 | GPU p99 | all | terrain tail | GPU tail |
|---|---:|---:|---:|---:|---:|---|---|---|
| R1A | 0 | 0.3% | 7828 | 15999 | 18943 | 39 0 265 2 57 2 24 18 1373 | 8:18 | 8:18 |
| R2B | 0 | 0.6% | 4800 | 6911 | 9727 | 35 0 213 1 70 0 16 61 2023 | 8:25 | 8:25 |
| R3B | 0 | 0.5% | 4683 | 6956 | 9727 | 247 0 136 27 1382 736 0 0 0 | 5:26 | 5:26 |
| R4A | 0 | 0.3% | 8957 | 17663 | 20479 | 267 1 84 1 14 2 2 1271 0 | 7:17 | 7:17 |
| R5B | 0 | 0.4% | 4841 | 6911 | 9727 | 42 0 237 1 97 2 6 1 2079 | 8:25 | 8:25 |
| R6A | 0 | 0.3% | 8528 | 20223 | 23039 | 218 1 97 4 3 10 346 3 1026 | 8:18 | 8:18 |
| R7A | 0 | 0.7% | 7023 | 16639 | 19455 | 29 0 237 1 95 38 1 1515 0 | 7:20 | 7:20 |
| R8B | 0 | 0.5% | 4562 | 6591 | 9471 | 33 0 224 0 84 1 3 22 2162 | 8:26 | 8:26 |

B would sit within 7 ms terrain in 4/4 and 14 ms GPU in 4/4. Not acceptance evidence. The terrain margin is
89, 44, 89 and 409 µs respectively. Even restricting the description to eight-listed tails, the arms are far
apart, but listing is not overlap and visits differ. This is an optimistic comparison, not a mathematical
lower bound or a measurement of how many exact fallback walks could fit.

### Walk-all restored, 2026-12-12

Linked the clean 5dd4449d13 baseline's `beams.o` (renamed entry point) beside the restored identity build's
object and called both shader builders with the count probe off: all 5,969 bytes of generated beam GLSL matched
both ordinary and replay paths. The surrounding actor, terrain, carried and light-check shader literals matched
in the objects too. Same-frame software replay using that verified reference, not separate live visits:
`glow-beam`, `glow-beam-own`, `glow-beam-coarse`, both viewpoints, original, four colours, eight and full
capacity, 24 byte-identical pairs. All six originals 0 darker, coarse-beamed 650 and 33,395 on the last set.
17 cone tests and 1,508 Linux checks passed. Build-host scratch `U-5DSCAMANDQYKV3QI-walk-*`.

### Step 2: ordinary comparison, reference machine, 2026-12-12

`mise run deploy U-5DSCAMANDQYKV3QI <run>`, A 5dd4449d13 walk-all, B cc921c2de7 skip, no probe or replay.
One round 15:57:29–16:26:53 UTC; turn number then build, M `frame-beams`, C `frame-beams-coarse`, O `frame-beam`
in that order each turn. Local run ids; build-host scratch `U-5DSCAMANDQYKV3QI-time-<id>/logs/` and `-time-round.log`.
Every gate passed (ok = exit 0 including near-meshed); all 24 held the lock exclusively, other CPU 0.2–0.6%,
none excluded or retried. Unfiltered µs, p99 upper bucket. Published = listed for every pair. All = frame counts
for 0/0, 1/1, …, 8/8 (own ends at 1/1); tails = pair:count, e.g. 5:2 means two 5/5 draws. Both tails include
the nearest-rank p99 sample, none truncated; per-sample ns in `console.log`.

| id | gate | terrain mean | terrain p99 | GPU p99 | all | terrain tail | GPU tail |
|---|---|---:|---:|---:|---|---|---|
| M1A | ok | 6208 | 10495 | 13183 | 241 2 70 1 22 1778 1 0 23 | 5:2 6:1 8:19 | 5:2 6:1 8:19 |
| M2B | ok | 9388 | 24319 | 27391 | 37 0 231 1 84 7 10 7 1134 | 8:16 | 8:16 |
| M3B | ok | 10136 | 18943 | 21759 | 270 1 59 0 12 6 1148 0 0 | 6:15 | 6:15 |
| M4A | ok | 7794 | 14847 | 17919 | 215 2 61 1 19 41 1481 0 0 | 6:19 | 6:19 |
| M5B | ok | 8900 | 17919 | 20991 | 234 1 65 0 9 3 36 111 1184 | 8:17 | 8:17 |
| M6A | ok | 8923 | 24063 | 26879 | 257 1 73 2 4 1 32 55 1203 | 8:17 | 8:17 |
| M7A | ok | 7658 | 15487 | 18175 | 249 1 86 0 23 6 10 1474 0 | 7:19 | 7:19 |
| M8B | ok | 9128 | 17919 | 20735 | 207 1 71 0 10 3 13 836 463 | 7:8 8:8 | 7:6 8:10 |
| C1A | ok | 7406 | 15359 | 18431 | 263 2 75 29 2 17 12 1497 0 | 7:19 | 7:19 |
| C2B | ok | 7401 | 15231 | 18175 | 221 2 65 4 3 1 1568 0 0 | 6:19 | 6:19 |
| C3B | ok | 10401 | 24575 | 27391 | 248 0 68 1 8 2 2 60 1080 | 8:15 | 8:15 |
| C4A | ok | 7809 | 18943 | 22271 | 28 0 154 1 66 0 3 2 1559 | 8:19 | 8:19 |
| C5B | ok | 10521 | 24063 | 26879 | 39 0 204 1 68 125 76 388 529 | 8:15 | 8:15 |
| C6A | ok | 8545 | 21503 | 24831 | 43 0 168 2 98 8 62 110 1210 | 8:17 | 8:17 |
| C7A | ok | 7493 | 18687 | 21503 | 272 1 78 1 16 210 5 23 1230 | 8:19 | 8:19 |
| C8B | ok | 7800 | 14335 | 17151 | 237 0 80 0 4 1 14 99 1363 | 7:2 8:16 | 7:2 8:16 |
| O1A | ok | 5037 | 7423 | 10198 | 251 2154 | 1:25 | 1:25 |
| O2B | ok | 6500 | 9471 | 12287 | 262 1742 | 1:20 | 1:20 |
| O3B | ok | 6471 | 9215 | 12159 | 232 1798 | 1:21 | 1:21 |
| O4A | ok | 4931 | 6719 | 9471 | 286 2154 | 1:25 | 1:25 |
| O5B | ok | 6959 | 9855 | 12671 | 246 1684 | 1:20 | 1:20 |
| O6A | ok | 4655 | 6399 | 9343 | 258 2238 | 1:25 | 1:25 |
| O7A | ok | 4937 | 6783 | 9727 | 252 2200 | 1:25 | 1:25 |
| O8B | ok | 6819 | 9215 | 12159 | 225 1755 | 1:20 | 1:20 |

Fixed rule: passes out of four per metric. Terrain means below average the four run means equally. Exposure
means pool frames within the build and workload, separately for the window and each tail; no timing filtered.

| case | terrain ≤7 ms | GPU ≤14 ms | terrain mean ms | listed all / terrain tail / GPU tail |
|---|---|---|---:|---|
| M A | 0 fail | 1 fail | 7.646 | 5.33 / 7.16 / 7.16 |
| M B | 0 fail | 0 fail | 9.388 | 6.01 / 7.41 / 7.44 |
| C A | 0 fail | 0 fail | 7.813 | 6.47 / 7.74 / 7.74 |
| C B | 0 fail | 0 fail | 9.031 | 6.00 / 7.40 / 7.40 |
| O A | 3 pass | 4 pass | 4.890 | 0.89 / 1 / 1 |
| O B | 0 fail | 4 pass | 6.687 | 0.88 / 1 / 1 |

Skip had more exposure on M but less on C, yet higher average terrain time on both. Listing is not fragment
overlap or visibility: neither difference isolates selection cost or savings per walk. Own tails were uniformly
one beam; even there B's lowest terrain p99 exceeded A's highest and its terrain mean rose 1.797 ms. No evidence
that the skip solves the miss. C still does not demonstrate a coarse walk.

### Implementation and earlier evidence
- Review: `BEAMS_GLSL_SKIP` uses a 2^-20 relative margin, not a proven error bound. `carried_tint` encodes
  retained strengths again; byte identity on software renders is not a guarantee across compiled GPU paths.
  `frames.sh` requires the three exposure lines only for `frame-beam*`, keeping them visible for other runs.
  Same-frame software replay repeated at the ordinary 300 ticks on all three beam sets: 24 identical pairs
  (six viewpoints × original, four colours, eight and full capacity), 0 darker in each original. Eight is the
  workload size; `MORK_LIGHT_SLOTS` is 31. Both new fixtures offset each eye and rotate each look, with a
  separate solid plane at a different axis, side or distance in each box. This checks whole pictures, not
  per-ray coverage. Linux unit-test 1508 checks, 0 failed. `mise run check` passed every stage but failed
  its unchanged 60 s budget (198 s under load). Build-host scratch `U-5DSCAMANDQYKV3QI-time-{glow-*,check}`.
- Step 2 (`client/src/beams.h`, `BEAMS_GLSL_SKIP`): 18 cone tests passed, including the shader text guard and
  2,048 generated comparisons against unsorted walks (open, rocky and wall boxes, different colours and carried
  seeds, fine, coarse and actor samples, with explicit soft-edge and split range/wall cases). `replica::check`
  unit test passed. Final ordinary Linux build and unit-test passed, 1508 checks, 0 failed.
  Ordinary skip build, software `scripts/glow.sh` on `glow-beam`, `glow-beam-own`, `glow-beam-coarse`: all six
  viewpoints 0 darker, including 650 and 33,395 coarse-beamed pixels on the last set. No performance inference.
  `env -u MORK_OUT mise run check`: all stages passed; time alone failed, 137 s then 72 s against 60 s on the
  loaded host.
- Same-frame replay: `MORK_BEAM_IDENTITY=1 scripts/build.sh linux` (diagnostic only; bundles refuse it), then
  `MORK_SOFTWARE_RENDER=1 scripts/glow.sh <set>` in the mise environment. After each judged shot, redraw the
  same actors and terrain without a pump or upload through separate unsorted walk-all pipelines and compare every
  RGBA8 byte; repeat with the same box and four beams (dominated red first, strong red, weaker blue, narrower
  and shorter green with its own soft edge). Uses the check's readback space after judging, no fragment counters.
  All 12 pairs identical at corner and side across the same three sets, 0 darker in each original. Coarse passed
  first try; on the loaded host own timed out once before shots then passed, watched timed out three times before
  shots then passed using `frames_run glow-beam glow-beam 2100 synced` with `glow.sh`'s seats and check needs
  (diagnostic only: 2,100 ticks lengthened both the derived shell hang guard and client deadline; not evidence
  of passing the ordinary visit or its guards). The ordinary runs above needed no extension.
- Ordinary exposure baseline (`client/src/beam_exposure.c`, `scripts/frames.sh`): Linux unit-test 1508 checks,
  0 failed, including delayed ring reuse, missing terrain and different span tails. Software `glow-beam-coarse`
  printed 0/0:34 and 1/1:317 published/listed frames; 346 timed, all four terrain tail samples 1/1, the GPU
  tail two each. No fragment probe. Tails include the nearest-rank p99 sample (ns, ties earlier first); frames
  with no world draw count as zero. A truncated tail is not comparable; retain the ordinary full-window timings.
- Criterion 1, the walk measured first (2026-12-11), on the reference machine through `mise run deploy
  U-5DSCAMANDQYKV3QI frame` (AMD VERDE, radeonsi, Mesa 25.0.7; powersave; run lock held; other processes 0.5 to 1.2 %;
  every run valid, exit 0). A probe build, not kept (in the build host's scratch, named after the unit, `-probe.patch`, on
  ec3a48fe): the terrain fragment stage walks `BEAM_PROBE_BEAMS` beams from the camera's eye along its forward, the
  design's cone (30° half angle, 20 m = 40 voxels, level 15 falling to 0), each through an open box of its own (83 a
  side, a bit a voxel, a storage read a voxel visited, an Amanatides-Woo walk capped at 80 steps), each beam's eye a
  hundredth of a voxel from the last so its set-up is not shared. The standing frame run (base set, the standing
  viewpoints that `content/sets/night.content.ts` uses too, at the budget's 128 m view distance) stood in for task 7's
  night run. Two interleaved rounds, 0, 1 and 7 beams; p99 / mean in ms (logs in the build host's scratch, named
  after the unit, `-runs/<b0|b1|b7>-<r1|r2>`):
  - 0 beams: terrain 4.10-4.16 / 3.40 and 4.10-4.14 / 3.37; GPU 6.78-6.85 / 5.46 and 5.43.
  - 1 beam: terrain 7.42-7.49 / 4.45 and 7.62-7.68 / 4.52; GPU 9.73-9.86 / 6.50 and 9.86-9.98 / 6.58.
  - 7 beams: terrain 31.7-32.0 / 8.47 and 32.3-32.5 / 8.53; GPU 34.8-35.3 / 10.56 and 10.61; frame interval mean 19.5
    ms (frames missed).
  - Per beam that covers much of the view: at least 3.3 to 3.6 ms of terrain p99, about 4 ms each with seven over one
    another. Actors' GPU unchanged (0.69 p99): the probe walks terrain only.
  - How far from the shipped walk: open boxes, so hidden faces walk their full length (dearer); seven beams on the same
    pixels (the worst overlap); no actors' pass, no edge margin, no outward soft edge, a fixed count (cheaper). A
    visible face's walk is the length a real box's would be.
  - Verdict: walk-all misses terrain's 7 ms share with the own beam alone and the GPU's 14 ms with seven. The owner's
    call returns with the numbers: sheet drive-calls/2026-12-11-beam (`dert check` sound), its recommendation checked
    by pi (anthropic/claude-fable-5-2; findings in the build host's scratch, named after the unit, `-sheet-check.txt`, all
    applied to the sheet).
- Core-then-measure, the walk on real boxes (2026-12-11), on the reference machine through `mise run deploy
  U-5DSCAMANDQYKV3QI frame-beam|frame-beam-glow` at efa6b71d42 (AMD VERDE, radeonsi, Mesa 25.0.7; powersave; run lock
  held; 128 m view distance). `frame-beam`: the eyes run's eight seats on `content/sets/beam.content.ts` (since gone), the windowed
  client wielding the flashlight over the roof it builds at beside the seven's glowsticks; `frame-beam-glow`: the same
  with the glowstick, the control. p99 / mean in ms (logs in the build host's scratch, named after the unit,
  `-beam-runs`):
  - Order A B B A B A A B (A beam), all eight valid (exit 0, other processes 0.5 to 1.4 %).
  - beam: terrain 7.49-7.74 / 5.91-5.98; GPU 10.24-10.50. glowstick: terrain 4.80-5.25 / 3.50-3.93; GPU 7.55-8.00.
    Actors 1.65 p99 in both.
  - The beam adds 2.3-2.9 ms at terrain p99 (the open-box probe 3.3-3.6). Verdict: misses the 7 ms share by 0.5 to
    0.75 ms; GPU within its 14.
  - Probes, not kept (diffs and logs in the build host's scratch, named after the unit, `-<probe>.patch` and
    `-<probe>-runs`):
    - block8, coarse blocks of 8 voxels, A B B A, the first beam run void (missed its 'connect-to-near-meshed' gate):
      beam 7.55-7.62 / 6.17 (one run), glowstick 5.06-5.25 / 3.90-3.98; no saving.
    - unwalked, the beam lit with no walk, A B B A, the first beam run void likewise: beam 5.25-5.31 / 4.00 (one run),
      glowstick 4.54-4.67 / 3.40-3.44; the walk is about 2.2-2.4 ms, the light 0.7 ms.
    - range12, the flashlight's range 12 m, a warm-up run not counted then A B B A, all valid: beam 7.49-7.62 /
      5.90-5.92, glowstick 5.12-5.18 / 3.82-3.88; no saving.
    - The glowstick arm ran 4.54-4.67 in the build without the walk and 4.80-5.25 in the three with it (across
      sessions): the walk's code may cost about 0.5 ms a frame with no beam drawn.
  - The owner's call returns with the numbers: sheet drive-calls/2026-12-11-beam-measured (`dert check` sound), its
    options checked by pi (anthropic/claude-fable-5-2) in passes, every finding applied (in the build host's scratch,
    named after the unit, `-measured-check*.out`).
- Criterion 2, the cone tests: `world::cone` (the walk in the box equal to the world's) and the replica's beam tests
  (turning in place, moving within and across voxels, a late box dropped, a third beam waiting) pass.
- Walk-cost probes ready for the reference machine (`task/beam-probes`, 2026-12-12):
  - Selection: `MORK_BEAM_WALK` (`default` or unset, `off`, `lean`), forwarded by `scripts/deploy.sh`, read at shader
    compile time in `client/src/beams.c` (`beams_shader`), printed as `beams: walk=<mode>` in the run log, and
    refused on any unknown value.
  - `off` compiles the walk and beam path out of `TERRAIN_FS` (`#define BEAM_WALK_OFF`, no `Beams` SSBO or `beam_*`
    uniforms referenced).
  - `lean` cuts live values across the loop (`at` and `left` packed in two `uint`s, `sign_of` dropped in favour of
    `per_unit`'s sign, `eye`/`origin` read from uniforms, `normal` dead before the loop, bounds checked once before
    the loop, no dynamic vector indexing) and adds the 2-voxel middle level (each 4-voxel block's 64 bits packed as
    eight 2-voxel sub-block bytes in `OpacityBox`, zero extra words and zero extra storage reads).
  - Local proof on the build host (`MORK_SOFTWARE_RENDER=1`, shots and logs in the build host's scratch,
    `U-5DSCAMANDQYKV3QI-probes/`):
    - `world::cone` (10 tests, including 48,000 randomized candidate points and a 2-voxel sub-block corner tie) passes.
    - Still own-beam shot (`beam` set, `--eyes --hand 1 --ticks 300`, 8435 runs drawn): `default` and `lean` are
      byte-for-byte identical (0 differing pixels of 921,600), while `off` differs by 42,723 pixels (the beam's lit
      terrain).
    - `glow` never-darker check passes under `default`, `off` and `lean` (0 darker, worst 0.000 levels on both
      viewpoints).
    - `frame-players.sh beam` (`default`, `lean`) and `frame-players.sh beam-glow` (`default`, `off`, `lean`) all
      exit 0 with `beams: walk=<mode>` logged; unknown `MORK_BEAM_WALK=bogus` is refused cleanly (exit 1).
- Walk-cost probes on the reference machine (2026-12-12, logs in the build host's scratch, `U-5DSCAMANDQYKV3QI-probes/deploys`, each run's log shows its beams: walk= mode): gpu-terrain p99 / mean in ms. (1) frame-beam-glow, the walk compiled in (default) and out (off), order A B B A B A A B; run 4 (default) was refused before measuring, deploy.sh printed its usage line (cause below): default 4.80-5.31 / 3.52-3.77 (3 runs), off 4.67-5.31 / 3.64-3.87 (4 runs). The walk's code has no detectable additional cost without a beam; the 0.5 ms seen across sessions was between-session noise. (2) frame-beam, default and lean, order A B B A B A A B, all valid: default 6.91-7.30 / 5.28-5.43, lean 5.63-6.59 / 4.38-4.62; whole GPU p99 default 9.73-10.11, lean 8.45-9.34. Lean saves about 0.9 ms of mean and 0.6-1.3 ms at p99 and holds the 7 ms terrain share in every run (0.4 to 1.4 ms under), where default misses it in 3 of 4. Both carry the 2-voxel middle level of ee12ac00; default already ran 0.3-0.6 ms under the first runs' 7.49-7.74.
- The lean walk is the one walk (2026-12-12): `MORK_BEAM_WALK`, the `off` path, the old default walk, the `beams: walk=`
  line and the switch's forwarding in `deploy.sh`, its unset in `measure-test.sh` and `beams` in `frames.sh`'s
  grep are gone; `beams_shader` joins one set of parts. The lean text is the walk unchanged (the 2-voxel middle level
  included), so the reference machine's lean numbers above stand for it; the measured run of the merged build is the
  owner's deploy. Tests, in `core/src/world/cone/tests.rs`: `OpacityBox::cell` (the walk's cell: block, sub-block or
  voxel) is pinned for each of a block's eight sub-blocks and voxels, and fails with the sub-block skip removed;
  `shader_clear`, a statement-for-statement Rust copy of the GLSL walk (the byte-packed position and steps left, the
  box read from the second of three slots, the others solid), equals `OpacityBox::walk` over 48,000 candidate points
  and the tie lines (more than 1000 clear and 1000 blocked), and fails with its tie rule flipped. The walk's whole
  text, helpers included, is extracted from `beams.h` and compared line by line, in order, with a copy held beside
  `shader_clear`; each shader-only mutation failed that test: the `p_left` repack shift `<< 8` to `<< 9`, `cell = 2` to
  `cell = 4`, one repeated `beam_advance` dropped. The declarations before the walk (`beam_bit`, `BEAM_WORDS`,
  `BEAM_COARSE_AT`, the other constants and uniforms) are pinned the same way, as C lines naming the Rust constants
  the copy uses; shader-only `at >> 5` to `at >> 4` and `BEAM_COARSE_AT`'s value changed to the box's words each
  failed it. No GL context runs in the suite, so the copy
  does not prove the GPU's arithmetic (division not correctly rounded, fused operations): the frame runs and the
  software-rendered shot (identical to the default walk's pixel for pixel) stand for that. On the build host `mise
  run check` passes (34 s of 60) and the suite passes (172 s of 151, unmeasured, load above 25); with the walk the
  only one, `MORK_SOFTWARE_RENDER=1 scripts/frame-players.sh beam` exits 0 (its first try timed out at load 31 before
  the near view was meshed, the second passed) and `scripts/glow.sh glow` shows 0 darker, worst 0.000 levels.
- The one-walk build measured on the reference machine (2026-12-12, `frame-beam` of 7e176865, four runs, logs in the
  build host's scratch under `U-5DSCAMANDQYKV3QI-onewalk2/`): gpu-terrain p99 / mean in µs, run 1 6400..6463 / 4526,
  run 2 5824..5887 / 4468, run 3 6528..6591 / 4606, run 4 6336..6399 / 4428. All four hold the 7 ms share (0.4 to 1.2
  ms under), as the lean probe's did; the commits since change only test code, scripts and STATE.
- Deploy run 4's refusal, cause suspected, not shown for that run (its log holds the usage line, not the pipe's
  statuses). `deploy.sh` checked the name with `printf | grep -qx` under `pipefail`. Reproduced under load with the
  real binary (`command grep`, no function in the script, the old pipe form, PIPESTATUS recorded): 1 to 7 nonzero pipes
  in 3000 in 8 of 8 parallel loops, every one statuses `141 0`, printf killed by SIGPIPE after grep quit at its first
  match (an earlier loop with a bare `grep` that was no function there gave 1 to 2 in 3000 in 5 of 8). So the hazard
  needs no wrapper. L-XWVFCA7F3VPDMFXR's exported `grep` function wrapper is a second possible cause, not
  reproduced here: this tool's shell defines `grep` as a function but does not export it (`declare -f`, not `-fx`),
  and whether the shell that launched run 4 exported it is unknown. Fixed in `deploy.sh` and the same shape in `lint-c.sh` with `command grep` on
  a here-string, fixed-string (`-qxF`, `-qF`), none left in 24,000 for the here-string form.
- The box's sizes in C have one source (2026-12-12): `MORK_BEAM_BOX_WORDS`, `MORK_BEAM_VOXEL_WORDS` and the other
  `MORK_BEAM_*` are consts of `capi/src/beams.rs`, which cbindgen exports to the header `beams.h` includes, and
  const asserts there tie each to the core's `BEAM_*`; no C macro repeats a value. Planted
  `MORK_BEAM_VOXEL_WORDS = 18523`: `cargo check -p mork-capi` failed (E0080, `MORK_BEAM_VOXEL_WORDS as usize ==
  BEAM_VOXEL_WORDS`), reverted.
- The flashlight in the base set (2026-12-12), as DESIGN part 4 and the plan's task 6 have it: `mork.light-sources`
  (`content/packs/mork.light-sources.ts`, a cone of 30 degrees and 20 m, level 15, `#fff1d8`) joins the deadvox
  pack's list and its spawn kit's second slot, behind the glowstick that stays wielded first. The measurement set
  `content/sets/beam.content.ts`, which added the flashlight to `frame-eyes`, is gone: `frame-players.sh beam` and
  `beam-glow` run on `frame-eyes` itself, as base now holds it. The owner's earlier call that it was no item of the base
  set's until its cost was judged (core-then-measure, 2026-12-11) is met by the four one-walk runs above, all under the
  7 ms terrain share. The base kit keeps its 4 slots (the game's choice); the test set's kit (glowstick, candle,
  flashlight, one empty slot) has 4 too, and `block`'s kit-slot test makes its larger kit from the test set's items
  itself rather than reading the base set's.
- Criterion 4, `the_flashlight_wielded_is_seen_by_every_client` (2026-12-12), in `server/tests/night.rs`, a phase of
  `every_client_sees_a_change_of_hand` rather than a test of its own (AGENTS.md, Adding a test: that test already holds
  the two clients, so `servers.txt` gains no line; both now hold the world, the carrier's too). The carrier takes the
  test set's kit slot 2 (a flashlight, added to `mork.test`, whose kit has 4 slots, the last one empty) into its
  hand: the watcher and the carrier each read through `mork_core_beams` one beam, the carrier's actor, with its level,
  colour, half angle cosine and range of the item, its eye in the eye's voxel, its look equal to `Beam::new`'s, its
  box's origin centred on that voxel and its words held; none before it (a point light) and none after (an empty
  hand). It fails with the look turned by 900 yaw steps in `LitActor::of` (planted, reverted).
- The never-darker check over beams (2026-12-12): `Replica::check_light` builds each published beam's box afresh
  (`light_beams`, the chunks and tops held, never the box the picture read) and walks it to every sample, `judge`
  taking the brighter of the beam's level and the sim's (`MorkLightCheck::beamed` counts the pixels a beam lights
  above the rest), on terrain sides and, with the actors' pass below, inside an actor's voxels. The oracle first walked to the point on the
  side's plane, from the beam's side, and 4 of 887k pixels failed at 9 levels: back faces of the beam, which the
  sim's walk lit and the shader (nudging 1/256 voxel along the face's normal, toward the eye) does not; the oracle now
  nudges the same way (`in_front_of_sides`). `scripts/glow.sh glow-beam` (set `glow-beam`, the flashlight in the
  watched player's hand by night; bundle-run.sh run of that name) under `MORK_SOFTWARE_RENDER=1`: 0 darker over both
  viewpoints (81717 and 49722 beamed pixels), and with the terrain shader's beam light halved (planted, reverted) all
  beamed pixels fail (worst 6.5 levels). Unit test `a_pixel_a_beam_lights_is_judged_against_the_walk_found_afresh`.
  The own beam and coarse terrain are below.
- The never-darker check over the own beam and over coarse terrain (2026-12-12): `glow.sh glow-beam-own` (set
  `glow-beam-own`: no headless player, so the windowed client's own player stands on the pad with the flashlight in
  its hand, `--hand 1`, which the windowed client takes in a run that flies viewpoints) and `glow.sh glow-beam-coarse`
  (set `glow-beam-coarse`: `glow-beam` with `coarse_beyond_m` [1, 2], so the pad's terrain beyond a metre or two is
  meshed coarser); both are bundle-run.sh runs. Both pass under `MORK_SOFTWARE_RENDER=1`, 0 darker of 887k judged
  pixels in each viewpoint (own 81835 and 49752 beamed, coarse 81830 and 49740), and with the terrain shader's beam
  light halved (planted, reverted) every beamed pixel fails in both (81841 and 49751 of 81841 and 49751 in the own run,
  worst 6.5 levels). The oracle no longer judges a coarse face at the point the shader walks to: a point on a plane is
  judged by the dimmer of its open voxels, each with the beam's level walked to the point from that voxel's side
  (`BeamSides`: in front, which the shader walks from, and behind), so a coarse face the shader lights from a voxel
  that is solid (the walk ends in it, dark) while the voxel behind is open and lit fails it. That gap did not show in
  this scene: no pixel failed on the unmodified shader, so the shader's walk is left as it is (a walk from both sides
  of a face, as `mesh_coarse` lights from the brightest of both, is the fix if a scene shows it). Not shown: a planted
  break that fails coarse faces alone.
- The actors' pixels are judged where the shader walks (2026-12-12): the actor shader never nudges a point off a
  voxel's plane, but the oracle nudged every sample within `EDGE_MARGIN` of one. The check's target now marks an
  actor's sample (`MORK_LIGHT_SAMPLE_ACTOR`, 2, added to its brightness by `lit_checked`), and the oracle takes such a
  sample as inside the voxel it lies in, whatever plane it is on, never nudged; `actors` counts them by that mark.
  Tested in `a_pixel_a_beam_lights_is_judged_against_the_walk_found_afresh` (an actor on a plane) and in the refusals
  (`the_check_refuses_what_is_no_pixel_of_a_picture`).
- The soft outward edge (2026-12-12), `BEAMS_GLSL_LIGHT`: a point up to `BEAM_EDGE_COSINE` (0.06 of a cosine) outside
  the cone's angle is lit by a level fading from the cone's to nothing, so the edge no longer cuts. The sim's cone is
  hard-edged and the soft edge only adds light outside it, so the picture is never darker; the three glow-beam runs and
  `glow` pass. Measured with the soft edge and the actors' pass in (27d3b392, below). The oracle checks the hard
  cone's minimum in the faded band; it does not check that the fade exists or its shape.
- The cone job's slots (2026-12-12): `a_chunk_let_go_under_a_cone_job_keeps_its_slot...` now asserts the cone job's
  pin as the one beyond the actor's light job (a carrier's own light job may read the chunk too), and
  `streaming_replacing_every_chunk_under_every_cone_job_still_finds_its_slots` takes the declared worst case through
  `Replica::retire`: streaming holding 800 chunks, 2 × 343 of them under cone jobs and let go, as many wanted: it fails
  with the reserve one slot short (685), and so with a reserve of 1 (checked, reverted).
- A beam's eye crossing a chunk's face (2026-12-12): `a_beam_whose_eye_crosses_a_chunks_face_keeps_its_box_until_the_next_is_built`;
  it fails with the kept pose not keeping the chunk frame (planted, reverted).
- Perf, on the build host, unmeasured (2026-12-12): the cone's sim query is the world scenarios' `cone_query::bench`
  (`server/tests/world.rs`, the ignored bench `scripts/world.sh` runs on the target, D-ZPKOLVF6FK4D3ZIK): one flashlight
  over a fixed 200,000 points filling the volume ahead of the eye through the base set's terrain, 15 % of them lit; a trial run here gave a
  point p50 121 ns through the box and 162 ns through the world's voxels, the 75,248-byte box built in about 2.3 ms; the
  reference machine's run is the figure. It replaces the ignored unit test `cone_query_cost` (148 ns a point, over
  scattered voxels). The upload: a box is copied to the GPU only when its slot changes (the eye enters another
  voxel or terrain under it changes), 75,248 bytes each; the frame runs below have the `gpu-upload` and `terrain-upload`
  spans (mean 63 to 70 us and 194 to 203 us), compared with a no-beam run in "The soft-edge build measured" below.
- The actors' pass measured (2026-12-12), four `frame-beam` runs of cac12e3a on the reference machine, in the build
  host's scratch, `U-5DSCAMANDQYKV3QI-tip/` (all exit 0); gpu-terrain p99 6528..6591, 6208..6230, 6080..6143,
  6400..6463 us (means 4651, 4565, 4439, 4759), gpu-actors p99 1696..1711, 1728..1743, 1712..1727, 1696..1711 us (means
  1544, 1573, 1571, 1566). Before the actors' pass gpu-actors p99 was 1648..1663 in all four runs.
- The actors' pass (2026-12-12), `client/src/actors_render.c`: `lit` takes `beam_light` at the fragment's own point
  (no side, so no nudge), through the same `beams_shader` walk and boxes as the terrain, bound as the terrain binds
  them (`actors_render_draw` and `actors_scene_draw` gain the beams); the check's oracle judges actor pixels against
  the beam's level at their point. `glow-beam` seats a second, idle player (`frames_seats`) beside the flashlight's
  carrier: 0 darker, and with the actors' beam light halved (planted, reverted) 117 and 29 pixels fail (worst 6.5
  levels). Unit test, an actor's surface beside the side, in `a_pixel_a_beam_lights_is_judged_against_the_walk_found_afresh`.
  The actors' pass costs a walk a fragment of an actor's body; its timed cost is gpu-actors above (p99 1728..1743 us
  with the beam, 1648..1663 without).
- The soft-edge build measured (2026-12-12), `frame-beam` and `frame-beam-glow` of 27d3b392 on the reference machine,
  logs in the build host's scratch, `U-5DSCAMANDQYKV3QI-27d3b392/`, both exit 0:

  | p99 (us) | frame-beam | frame-beam-glow (no beam) |
  |---|---|---|
  | gpu-terrain | 6464..6527 | 4608..4671 |
  | gpu-actors | 1728..1743 | 1648..1663 |
  | gpu-upload | 136..137 (mean 65) | 140..141 (mean 69) |
  | terrain-upload (cpu) | 392..395 (mean 208) | 360..363 (mean 197) |

  These are differences between two runs of aggregate upload spans (`gpu-upload`, `terrain-upload`), not the beam's own
  upload cost: the spans hold the terrain's and the light slots' uploads too, and the beams' uniforms are applied while
  drawing (`client/src/window_main.c`, the draw), outside both spans, so that work is not in the figures. The deltas
  show only that the spans were not higher with a beam by more than they differ between runs. No span of the beam's
  own was added.
- The both-sides walk measured (2026-12-12), `frame-beam` and `frame-beam-glow` of 15367602 on the reference machine,
  logs in the build host's scratch, `U-5DSCAMANDQYKV3QI-15367602/`, both exit 0 (that build walked the back side of
  every face, coarse or not):

  | p99 (us) | frame-beam | frame-beam-glow | (27d3b392 frame-beam) |
  |---|---|---|---|
  | gpu-terrain | 7424..7487 | 5120..5183 | 6464..6527 |
  | gpu-actors | 1728..1743 | 1664..1679 | 1728..1743 |
  | gpu-upload | 208..209 | 192..193 | 136..137 |
  | terrain-upload (cpu) | 1104..1119 | 936..943 | 392..395 |

  The back walk on every face cost about 1 ms of gpu-terrain p99, so the next build walks the back of coarse faces
  only (the face's mesh level carried into the shader), and wants new runs. The upload spans moved with the runs
  (frame-beam-glow's too), so their differences are the runs', not the beam's.
- The coarse-only back walk measured (2026-12-12), b2cee61d against 27d3b392 (front only: no back walk, so a coarse face
  across a wall is lit by its front side alone, which the never-darker check judges darker than the mesh), each built
  and deployed from its own checkout, `frame-beam` then `frame-beam-glow` a turn, order A B B A B A A B (A 27d3b392,
  B b2cee61d), all sixteen exit 0, other processes 0.0 to 0.7 %; logs in the build host's scratch,
  `U-5DSCAMANDQYKV3QI-ab-logs/`. gpu-terrain p99 / mean in ms, a run each:

  | | frame-beam p99 | frame-beam mean | frame-beam-glow p99 | frame-beam-glow mean |
  |---|---|---|---|---|
  | A front-only | 5.95, 6.27, 6.53, 7.10 | 4.63, 4.85, 4.89, 5.10 (4.87) | 4.67, 4.74, 4.80, 5.18 | 3.42, 3.57, 3.71, 3.83 (3.63) |
  | B coarse-only | 7.10, 7.30, 7.36, 7.36 | 5.00, 5.13, 5.20, 5.28 (5.15) | 4.74, 4.80, 5.18, 5.25 | 3.55, 3.57, 3.64, 3.64 (3.60) |

  Without a beam the two builds are the same (mean 3.63 against 3.60), so the session's drift of the first runs (glow
  +0.64 ms against the earlier session's) is the session's, not the build's: within these runs glow moves 0.4 ms between
  its own repeats. With a beam, the coarse-only build is 0.28 ms of mean and 0.93 ms of median p99 above the front-only
  build (6.4 against 7.35), as a comparison of the two builds: not the second walk's own cost (see the scenario's
  reach, below). Front-only held the 7 ms terrain share in three runs of four (the fourth 7.10, 0.1 over); coarse-only
  misses it in all four, by 0.1 to 0.4 ms. What the back walk buys is a coarse face (a far chunk's mesh, lit from the
  brightest of the cells on both sides) that a wall hides from the eye's side but not from its other side, lit as the
  mesh and the never-darker check hold it; without it such a face is dimmer than the sim's level (the planted break
  in the coarse-face rule's entry above).
- Front-only against the check and the eye (2026-12-12, software render, `glow-beam-coarse`, e79b1bde with
  `beam_light`'s back walk switched off, the unchanged check): it passes, 0 darker on both viewpoints, with the same
  counts as the shipped build (corner 548,339 coarse, 650 coarse-beamed; side 597,006 coarse, 33,395 coarse-beamed; the
  build with the back walk gave the same, 0 darker). The two builds' side shots look the same: no coarse face on this
  set's terrain is lit differently by the back walk. That does not settle the rule: the check now takes the brighter
  open voxel for a coarse face and the front for a fine one, where the accepted decision says the dimmer, and the
  wall model of the shader's tests is a case that the front alone is darker than (Harvest); the set is no scene that
  shows it, and it is held by the unit tests of the shader's model.
- Walk once, tried and reverted (2026-12-12; 37e7a08d, reverted): one walk to the side of a coarse face the eye is not
  on, answering for both sides. It was not exact: the premise (the walk to the far point passes the near voxel) fails
  with the eye in the face's plane and with a ray that crosses the plane out of the face's voxel column, which then
  kept two walks, and two rays a 128th of a voxel apart can part round an opaque voxel's edge, so it lit 51 of 190,000
  lattice faces brighter than two walks (0 darker; the bound on how much brighter was not tested). It saved nothing
  measurable (below), so the two walks stay. Measured (2026-12-12), `frame-beam` and `frame-beam-glow` on the
  reference machine, all 32 deploys exit 0, logs in the build host's scratch, `U-5DSCAMANDQYKV3QI-once-logs/`. A is
  e79b1bde's code (two walks), B walk once, F 27d3b392 (front only). gpu-terrain p99 / mean in ms, a run each (the
  rounds' orders: A B B A B A A B with glow; B A A B A B B A; F A A F A F F A):

  | | frame-beam p99 | mean (avg) | frame-beam-glow p99 / mean |
  |---|---|---|---|
  | A, round 1 | 6.53, 7.17, 6.91, 7.94 | 4.67, 5.30, 4.89, 5.21 (5.02) | 4.93, 4.80, 5.12, 5.18 / avg 3.68 |
  | B, round 1 | 6.66, 7.42, 6.14, 6.85 | 4.96, 5.28, 4.87, 4.89 (5.00) | 4.86, 4.86, 5.06, 5.06 / avg 3.68 |
  | B, round 2 | 7.17, 7.30, 7.42, 7.17 | 5.11, 5.24, 5.27, 4.73 (5.09) | |
  | A, round 2 | 6.78, 7.30, 7.10, 6.46 | 4.87, 5.12, 4.80, 4.78 (4.89) | |
  | A, round 3 | 6.85, 6.59, 6.66, 7.23 | 5.02, 4.85, 4.79, 5.00 (4.92) | |
  | F, round 3 | 6.14, 6.34, 6.40, 7.17 | 4.57, 4.74, 4.74, 4.95 (4.75) | |

  Walk once (B, 8 runs) is no cheaper than two walks (A, the same two rounds' 8 runs): mean 5.05 against 4.96, p99
  median 7.17 against 7.00, three runs of eight under the 7 ms share against four. The predicted saving of 0.5 to
  0.8 ms of p99 from one walk instead of two is disproved. Two walks against front only, as builds (not the second
  walk's own cost): round 3, mean 4.92 against 4.75 (+0.17 ms), median p99 6.76 against 6.37 (+0.39 ms); the first
  comparison, +0.28 ms and +0.93 ms. The sessions drift (the two-walk build's own mean ran 4.89 to 5.15) and one
  build's p99 spreads 1.5 ms between runs (6.46 to 7.94). The own beam reaches 20 m and coarse terrain starts past
  48 m, so this scenario lights almost no coarse faces: the gap between the builds may be the shader's size or
  register pressure, not the second walk, and these runs cannot say. The share (7 ms at p99) is missed by the two
  walks in nine of sixteen runs, and by front only in two of eight.
- The measure-first round (2026-12-12), on the reference machine through deploy under its lock (28 deploys, other
  agents deploying there too; logs in the build host's scratch, `U-5DSCAMANDQYKV3QI-round/`), b3299cb1 (two walks, A)
  and the same with the coarse face's back walk off (front only, F). gpu-terrain p99 is the bucket's upper bound; the
  rule is the one fixed above (3 of 4 runs at most 7 ms terrain, at most 14 ms whole GPU). Three runs failed their
  gate with no near-meshed mark (runs 9 and 19 of the eight flashlights, 14 of glow): they are excluded from the
  table and its verdicts, and kept as diagnostics below. Terrain p99 / mean, whole-GPU p99, in ms, valid runs:

  | case (valid runs) | terrain p99 | terrain mean | GPU p99 | holds terrain / GPU |
  |---|---|---|---|---|
  | own beam, A (4: order A F F A F A A F) | 6.96, 5.95, 5.89, 6.66 | 4.87, 4.72, 4.53, 4.93 | 9.7, 9.0, 8.7, 9.5 | 4 of 4 / 4 of 4 |
  | own beam, F front only (4) | 6.46, 6.91, 7.04, 7.10 | 4.75, 4.92, 5.06, 5.16 | 9.4, 9.7, 9.9, 9.9 | 2 of 4 / 4 of 4 |
  | own beam, glow, no beam (3) | 4.74, 5.12, 4.86 | 3.57, 3.71, 3.56 | 7.6, 7.9, 7.7 | 3 of 3 / 3 of 3 |
  | the most beams, eight flashlights (2) | 25.34, 15.10 | 9.71, 8.32 | 28.2, 17.9 | 0 of 2 / 0 of 2 |
  | eight flashlights, coarse from 8 m (4) | 19.46, 21.50, 19.71, 6.20 | 7.42, 8.92, 7.81, 4.16 | 22.3, 24.3, 22.8, 9.0 | 1 of 4 / 1 of 4 |
  | own beam, coarse from 32 m (4) | 5.31, 5.63, 6.21, 5.89 | 4.22, 4.15, 4.77, 4.20 | 8.2, 8.6, 9.0, 8.7 | 4 of 4 / 4 of 4 |
  | glow, coarse from 32 m (4) | 3.62, 4.35, 4.22, 3.74 | 2.94, 3.21, 3.21, 3.01 | 6.4, 7.1, 6.9, 6.5 | 4 of 4 / 4 of 4 |

  (The whole-GPU figures are the upper buckets, to a tenth, in the order of the runs.) The failed runs, diagnostics
  only: the eight flashlights' runs 9 and 19, terrain p99 8.96 and 9.98 ms, GPU 11.9 and 12.8; glow's run 14, terrain
  4.61, GPU 7.4. Even two valid replacements could not bring the eight flashlights to 3 of 4. Verdicts against the
  rule: the own beam holds the share with the two walks (4 of 4) and misses it front only (2 of 4; F's 7.04 bucket
  spans 6.976 to 7.039 ms, so it fails the upper-bound rule, not necessarily the exact threshold). A's mean is 0.21 ms
  below F's (4.76 against 4.97), where the two earlier comparisons had F 0.28 and 0.17 below: the three disagree in
  size and the last in sign, and why is not known. They compare two shader variants, not an executed back walk: in
  this scene the coarse points lie outside the own beam's reach and the range rejection comes before the second
  traversal, so the back walk is not run. The own beam over glow costs 1.2 ms of terrain mean (4.76 against 3.61) and
  1.5 ms of p99 median (6.3 against 4.9). The most beams do not hold the share: both valid runs are 8 to 18 ms
  over it in terrain p99 and 4 to 14 ms over the GPU's. The eight-seat run records neither the beams published nor
  those visible, nor the coarse pixels lit, so it cannot say that all eight contribute, which overlap, or what each
  costs; the spread between runs (8.96 to 25.34 ms) is undiagnosed. `frame-beams-coarse` changes the terrain mix, not evidence
  of coarse illumination or back-walk cost. The zero coarse attempts below are credible: 8 m selects a chunk ring,
  not a sphere, and the seats don't target coarse faces. `glow-beam-coarse` is the separate never-darker check.
- Coarse terrain nearer, the owner's question (2026-12-12; answered, nothing changed in the base). The distance is the
  client content's `world.view_distance.coarse_beyond_m`, `[48, 96]` in `content/local/client.ts` (and 3/8 and 3/4
  of the horizontal distance in `content/sets/trial.ts`): chunks past the first are meshed in 2-voxel cells, past the
  second in 4-voxel ones, rounded up to whole 8 m chunks. D-CBCY4M2MH23FPM7A names the 128 m by 48 m view distance
  "far terrain coarsened" and measures every budget at it, D-ZNEPML7YU2PGJMU4 sets coarse meshes by these distances
  and says the whole view holds the terrain share from every flown viewpoint; D-ZS43UVPNS5JBWJAV records the reason
  (the pages drawn). Run: `frame-beam-near` and `frame-beam-glow-near`, the set `frame-eyes-near` (a content override
  of `coarse_beyond_m` to `[32, 64]`), four runs each beside the base's, not interleaved with them (the base's ran in
  the first half of the round, the near cases among the second's cycles). Nearer, at 32 m: terrain mean falls 0.43 ms
  with the beam (4.76 to 4.33) and about 0.52 without (3.61 over the three valid runs to 3.09), p99 about 0.5 ms (own
  beam, median of runs 6.3 to 5.8), whole GPU p99 about 0.5 ms; every run held the share. The near-meshed gate's own
  size changes with the threshold (fewer fine chunks to mesh), so a run's start differs too. The beam's coarse faces do not change: the own beam
  reaches 20 m, so a coarse boundary at 32 m (or 48 m) is out of its reach, and only a boundary within about 20 m of a
  carrier (or a watched beam, as `frame-beams-coarse`) lights coarse faces. The look: 2-voxel cells start 16 m
  nearer, where fog (from 80 m) has not begun; shots of both distances were taken afterwards (the owner's look,
  `/opt/coding/share/mork/beam-coarse/`, five daylight viewpoints each). The pages the session allocates for the fine level follow the distance: 121 columns instead of 225 by
  `mesh_pages`'s count, an allocation, not the columns drawn (a chunk keeps its level a chunk past its border).
- The cone bench on the reference machine, with the timed builds held by `black_box` (the final code; its
  percentiles are of batch averages, not of single queries): 144 / 152 ns a
  point through the box (p50 / p99), 183 / 193 through the world's voxels, the 75,248-byte box built in 2.59 ms at p50
  (2.63 at p99), 30,504 of 200,000 points lit. Before `black_box`: 145 / 153, 183 / 194, 2.72 ms.
- The coarse-face rule (2026-12-12): a coarse face stands for the cells on both sides and is as bright as the brightest
  of them. The sample carries the face's mesh level (`COARSE_SAMPLE`, 4, added to its brightness, as the actor's 2): the
  oracle (`judge`) judges a coarse face by the brighter level of its two open voxels and counts it in `coarse` and
  `coarse_beamed`, and a fine face by the voxel in front alone, as fine glass and lamps leave open voxels on both of
  their sides too (a count of open voxels is no sign of a coarse face). The shader (`beam_light`) walks the back of a
  coarse face only, each side's point with its own angle, range, fade and walk (`beam_at`), and takes the larger.
  Tests: `a_settled_frame_is_judged_against_the_sims_light_found_afresh` (the oracle: 7 against 8 drawn on a coarse
  face is darker; a fine face is no coarse one), failing with the oracle back at the dimmer rule; and, for the shader,
  `a_coarse_face_is_lit_by_the_brighter_of_its_sides_and_a_fine_one_by_its_front`, a transcription of `beam_light`
  (`shader_beam_light`, tied to the source text by `the_shaders_light_is_the_copy_here`) over a one-voxel wall whose
  face turned away from the eye has a shadowed front and a lit voxel behind it, and over 20,000 faces of the rocky
  world, never darker than either side; the wall's coarse result equals the lit side's own unrounded strength, and
  `a_coarse_face_across_the_cones_edge_has_the_strength_of_the_side_inside` puts the front point outside the cone and the
  behind point inside. Both fail with the exact old selection planted (the behind point's visibility with the front
  point's strength; reverted). It fails with the back side not read (a unit test, not a drawn scene: no drawn
  scene was found that fails, as the case is rare in a lit scene). `glow-beam-coarse` sets `coarse_beyond_m` to `[0, 8]`
  (a distance rounds up to 8 m chunks, so 1 and 2 m were both one chunk): its viewpoints judge 650 and 33,395
  coarse-beamed pixels, 0 darker, and `glow.sh` fails the run unless it judges some. The shader changed.
- Criterion 3, the cone job's inputs (2026-12-12), in `core/src/replica.rs`: `a_cone_job_waits_for_a_chunk_on_its_way_
  and_the_tops_of_a_followed_column_and_leaves_out_the_rest` (no chunk wanted and no column followed: nothing given,
  job asked; a chunk on its way or a followed column whose tops are unknown: unasked; a chunk refused: left out; a chunk
  held: its slot), failing with either wait removed (checked each, reverted). The chunk slots' reserve:
  `CONE_SLOT_RESERVE` (`MAX_CONE_JOBS_OUT` × 343 = 686) comes on top of `MorkSessionSpec::slots()`, so the footprint
  grows by 686 chunk slots (2.8 MB of payload bytes at one byte a voxel, 4096 a slot, and their headers), and the client
  content's `spare_slots` and resident chunks are bounded by what is left of `MAX_SLOTS`. `a_chunk_let_go_under_a_cone_
  job_keeps_its_slot_from_the_reserve_not_streamings`: with a cone job out and its chunk let go, the slot is retired, not
  free, and streaming still has `resident_chunks + spare_slots` free; it fails with the reserve 0.

- Step 1, count probe review fixes (2026-12-12): `mise run check` passed (23 s of 60), `mise run build` passed,
  `scripts/unit-test.sh linux` 1505 checks, 0 failed. Both probe runs are listed and drawn by `bundle-run.sh`,
  neither measured nor recorded. `MORK_SOFTWARE_RENDER=1 scripts/frame-players.sh beams-probe` exited 0 on
  llvmpipe: 204 frames, 181 slow, 18 fast, 1 unmatched, 4 unread. Slow frames averaged 2.70 published and listed,
  0.01 cone rejects; of 158,154,116 fine fragments the own beam attempted 66,431,068, clear 57,977,473,
  skippable 1,457,513. A smoke test only, not a performance result. Neither shader discards or writes depth.

### Step 1: eight-flashlight counts, reference machine, 2026-12-12

`mise run deploy` under the lock, clean b8af281220, P = `frame-beams-probe`, C = `frame-beams-coarse-probe`
(coarse from 8 m). Diagnostic runs have no scenario-store id: local ids below in order, deploy starts UTC, logs in
build-host scratch `U-5DSCAMANDQYKV3QI-proberun/<id>-1/`. All valid (exit 0, near-meshed present, other CPU
below), none excluded or retried. Each also had one unmatched frame (no beams or fragments), four unread at end,
none undrawn or from before the window. Slow = instrumented terrain over 7 ms, fast = at most 7 ms. Beam means
are published/listed/cone-rejected per frame as printed (0.00 need not mean exactly zero).

| id | start | other CPU | slow frames | slow beams | fast frames | fast beams |
|---|---|---:|---:|---|---:|---|
| P1 | 15:01:48 | 0.2% | 495 | 4.85/4.85/0.00 | 145 | 0/0/0 |
| C1 | 15:03:27 | 0.3% | 488 | 5.83/5.83/0.02 | 188 | 0/0/0 |
| P2 | 15:04:20 | 0.4% | 440 | 6.64/6.64/0.06 | 165 | 0/0/0 |
| C2 | 15:05:15 | 0.3% | 484 | 6.54/6.54/0.17 | 109 | 1.56/1.56/0 |

Slow totals: attempted/clear with positive level/skippable (skip can include clear walks). Remote = weighted
unique histogram minus own. Each coarse row counts fragments once; front and back each independently had zero
attempts, so both splits are zero on each side. Fast: no walks of any kind, no fragments except C2 fine 1,139,156.

| id | kind | fragments | own | remote | skippable % of remote / % of all |
|---|---|---:|---|---|---|
| P1 | fine | 458774611 | 189724540/161318190/31107768 | 278579523/217734687/102854697 | 36.9% / 28.6% |
| C1 | fine | 312654876 | 185946838/160117510/38509801 | 303553081/251675216/136552311 | 45.0% / 35.8% |
| P2 | fine | 393524060 | 169092537/134632603/36925442 | 314390029/270405788/154893904 | 49.3% / 39.7% |
| C2 | fine | 311117873 | 174807090/147599603/36077681 | 323469059/277682122/162933039 | 50.4% / 39.9% |
| P1 | coarse | 23064781 | 0/0/0 | 0/0/0 | — |
| C1 | coarse | 160852596 | 0/0/0 | 0/0/0 | — |
| P2 | coarse | 21056667 | 0/0/0 | 0/0/0 | — |
| C2 | coarse | 145164251 | 0/0/0 | 0/0/0 | — |
| P1 | actors | 8786206 | 8414164/8414164/0 | 0/0/0 | — / 0% |
| C1 | actors | 7571241 | 7213636/7213636/266936 | 1311603/1311603/998579 | 76.1% / 14.8% |
| P2 | actors | 7893976 | 7547710/7547710/355522 | 2373860/2373860/1910366 | 80.5% / 22.8% |
| C2 | actors | 9095574 | 8130996/8130996/115067 | 2754657/2754657/2236717 | 81.2% / 21.6% |

Unique beams per fragment, slow frames. Entries are fragment counts for 0, 1, 2, … beams, trailing zeros omitted.
A/C/S count all beams attempted/clear/skippable. O counts remote attempts **where own attempts**, so O[0] is own
alone, O[1] own plus one, etc. Recovered from A and remote-attempt histogram R: O[k] = sum through k of R − A
(own moves a fragment up one bin); checked sums against own attempts. No overflow bins populated. For coarse and
fast, A/C/S have only bin 0 (fragment counts above), O empty.

| id | kind | A | C | S | O |
|---|---|---|---|---|---|
| P1 | fine | 172447271 159169299 82822342 33868457 10451501 15741 | 206671975 154761999 72882152 19323107 5119637 15741 | 358566780 71604316 23468137 5119637 15741 | 105732013 61216906 14278450 8481430 15741 |
| C1 | fine | 37695860 131258236 88219329 41215201 13176957 1086164 3129 | 69071790 123337354 81121533 31040621 7330576 749873 3129 | 190302169 79529229 33693682 8376794 749873 3129 | 90557841 63351944 22229242 9019418 785264 3129 |
| P2 | fine | 138603929 105137640 90779203 41532604 15177470 2280456 12758 | 170466876 97776091 81954687 31810975 9669912 1832761 12758 | 265529812 79375487 35270701 11502541 1832761 12758 | 67386701 66686042 24678990 8871770 1460521 8513 |
| C2 | fine | 42848086 122985761 84494575 41981368 14438203 3617617 749604 2659 | 70522614 115135323 81731360 31989890 8636154 2448455 651418 2659 | 182452130 78089998 35139640 11759714 3022314 651418 2659 | 89307976 48830257 23999242 10490836 1690577 485543 2659 |
| P1 | actors | 372042 8414164 | 372042 8414164 | 8786206 | 8414164 |
| C1 | actors | 311517 5994209 1265515 | 311517 5994209 1265515 | 6305726 1265515 | 5948121 1265515 |
| P2 | actors | 238294 5389794 2265888 | 238294 5389794 2265888 | 5628088 2265888 | 5281822 2265888 |
| C2 | actors | 561705 7029266 657422 847181 | 561705 7029266 657422 847181 | 7590971 657422 847181 | 7007868 275947 847181 |

The fast group supplies no comparable walking workload. The counts do not price a walk, sorting, bounds or GPU
divergence, establish savings or budget compliance, explain earlier p99 scatter or gate failures, or show what
happens with eight overlapping beams. The instrumented split need not match ordinary frames.

## Harvest
- [x] decision: beam-limits recorded in D-CBCY4M2MH23FPM7A; revisit on traversal, coarse workload or reference machine changes.
- [x] perf: owner approved the `frame-beams` exception on eight fresh visits. Spread, loading and missing near-meshed risk remain. No renderer or gameplay change.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: L-PHS43FAQOWGSQ7D2 — on the reference machine a per-pixel voxel walk of a flashlight's cone (20 m, one storage read a voxel)
  costs terrain about 3.3 to 3.6 ms at p99 for one beam covering much of the view and about 4 ms a beam with seven:
  three times the spike's shadow pass for the whole view, so a plain per-pixel walk does not fit beside terrain.
- [x] learning: L-PHS43FAQOWGSQ7D2 — on real boxes with a coarse level a bit a 4-voxel block the walk still costs terrain 2.2 to 2.4 ms at
  p99 for the own beam on the reference machine, and neither blocks of 8 nor a 12 m range save any of it, so the cost
  does not follow those two settings; where in the walk it goes is not measured. The beam's light without the walk
  costs about 0.7 ms.
- [x] perf: removed the count probe, including its fixed state and extra 96 KiB of shader source capacity.
  The diagnostic's timings cannot establish a saving.
- [x] learning: L-6QFB4PLKSGGFDO3W — moving the coarse boundary to 8 m gave many more coarse fragments but no coarse walks in either
  count run. A coarse-distance setting alone does not demonstrate coverage of the two-side path.
- [x] learning: L-6QFB4PLKSGGFDO3W — comparing replays of a single GPU frame holds poses and streaming fixed; separate visits do not.
  For timings, compare ordinary published/listed distributions and both tails; publication does not prove a walk.
- [x] perf: interleaved remote-clear with ordinary walk-all on `frame-beams`; removing remote walks cut
  terrain p99 from 15.999–20.223 to 6.591–6.956 ms across builds, leaving little room for real visibility.
  No exact replacement built or priced. The engineering round below separates candidate and baseline costs.
- [x] perf: split `frame-beams` with four valid runs each. Median terrain p99 3.359 ms without beams, 5.023
  with candidates, 7.294 with own walk too, 21.887 with every walk; walk-all misses both budgets in 4/4
  in the split against the original limits. Exact paired reads removed (0/4 both). No new saving; owner accepted slower tails.
- [x] learning: L-PHS43FAQOWGSQ7D2 — removing every remote wall test left terrain within budget 4/4 in one round but only 1/4
  in another. No reliable allowance for lookup and fallback follows from an invalid picture or listed counts.
- [x] perf: timed the shader skip against walk-all, with bounded exposure recording on both. Both many-beam
  cases still fail both shares; the skip also lost the own-beam terrain pass. Coarse-walk cost and the earlier
  near-meshed misses remain open; no CPU cull built, no isolated selection or per-walk cost inferred.
- [x] learning: L-VCKWO74LT757ZCNY — on radeonsi even the one-beam workload paid 1.797 ms more terrain mean with the selector.
  A dynamically indexed per-fragment array (31 strength pairs) can raise register pressure or spill even when
  no ranking is useful. Neither registers nor scratch were measured; extra instructions and control flow also
  changed. Counted skippable walks alone do not predict a speedup.
- [x] learning: L-6QFB4PLKSGGFDO3W — the eight-seat workload is not shader capacity (31 slots), and even an eight-seat run can have
  no eight-beam draws. Published/listed counts do not measure overlap or per-fragment walks.
- [x] perf: measured the walk on real boxes at one and eight listed beams, isolated CPU/GPU box transfers
  over whole visits, storage and upload bytes, box build and cone query and ordinary eight-seat tails.
  No attribution gap remains. Did not extrapolate simultaneous eight-box transfer time or infer marginal
  costs from overlapping beams; visit variability remains in the backlog below.
- [x] learning: L-6QFB4PLKSGGFDO3W — on the reference machine the two walks and the front-only build are not told apart on the own beam: the
  back walk's gap to front only was +0.28 and +0.17 ms of terrain mean in two comparisons and -0.21 ms in the round
  after, whose own-beam scene does not run the back walk at all (the coarse points are out of the beam's range, which
  is rejected first), so they compare two shader variants; compare builds only within one interleaved round.
- [x] decision: coarse terrain's distance stays at 48 m (owner, keep-48; the shots are on the shelf,
  `/opt/coding/share/mork/beam-coarse/`): the figures are in Evidence; `[32, 64]` instead of
  `[48, 96]` moves both thresholds and took about 0.4 to 0.5 ms of terrain mean (cases not interleaved) and nothing of
  the beam's coarse faces, which only a boundary within about 20 m of a carrier reaches. The distance is named in
  D-CBCY4M2MH23FPM7A (every budget measured at the 128 m by 48 m view distance, far terrain coarsened) and
  D-ZNEPML7YU2PGJMU4 (`coarse_beyond_m`); a change of it is an owner's call on those.
- [x] backlog: B-ZUUK5KMW4SSQJQCZ — the eight-flashlight frame (`frame-beams`) varies from 9 to 25 ms of terrain p99 between runs of one
  build and fails its near-meshed gate in two of four: step 1 counted publication, listing and coarse walks;
  investigate the mark misses and remaining timing scatter separately from the approved exception.
- [x] decision: the never-darker check's coarse-face rule: done 2026-12-12 on the owner's beam-round answers.
  D-YFHP4XFISQ2KNXGW now says a coarse face is held to the brighter of its two open voxels and a fine face to the front
  voxel (`judge`, `core/src/replica/check.rs`), and D-ZS43UVPNS5JBWJAV that every beam is occluded by a per-pixel walk
  with no shadow pass (the shader walks a coarse face's two sides, the brighter taken). Two walks for the own beam
  were ruled too.
- [x] backlog: B-FST7PR3MD2DA3O2S — a shot showing an actor lit by the beam, not just the check's count.
- [x] backlog: B-MYNFBMIFAARMAJCS — the GLSL walk against the sim's beyond equal times: it compares with `<` and `==` where `Walk::earlier`
  uses `total_cmp` (NaN and signed zero differ), GLSL's division is not bound to round correctly and a GPU may fuse
  what the copy in `cone/tests.rs` does not, and a point on an inner edge is nudged along its normal only, where
  `carried_light` nudges both ways; the copy settles equal times in `f32`, a GPU shot against the sim's lit voxels
  would settle the rest.
- [x] learning: L-XWVFCA7F3VPDMFXR — a `printf | grep -q` under `pipefail` fails when grep exits at its first match while printf is still
  writing, so a check that is true can answer false on a loaded host; test a list with a here-string.
- [x] backlog: B-DICIGF57OE64DZ7X — a `LitActor`'s beam is not checked as its other fields are (level, range against
  `MAX_CONE_RANGE_VOXELS`, a finite eye and look, the eye voxel equal to `eye`), though the box's size and the walk
  staying in its box rest on them.
- [x] backlog: B-QAZ3Z3VGDLT6MFM5 — slot reuse with a cone job out, `mork_core_beams` and `MorkBeam`'s layout in
  `capi/tests/c_api.rs`. No backlog for putting away and re-wielding while a job is out or scheduling the own beam first: b364edf0 tests both.
- [x] backlog: B-VH2I2MFFNR4SD5YT and B-HNIR3OZ6MEFIRBP4 — cleanups from the review: one slot mirror for `beams.c` and `carried.c`; the two-way dependency between
  them (`carried_upload` uploads beams, the beams' GLSL uses `carried_tint` and `carried_eye`); `BeamLights` keeping
  whole `MorkBeam`s with pointers past the pump; the third stringify pair; cone jobs folded into the light jobs'
  counters and time; a box for a beam put away counted as orphaned; DESIGN part 4 beside the code now in its box size,
  buffers and job inputs (cone shape updated; check the pose in the tables).

## Log
- 2026-12-12 CI 49018610084 green on ef328460; isolated the box upload and paired one/eight-beam GPU
  contrasts on the reference machine, then removed the diagnostic. No budget or target changes.
- 2026-12-12 temporary diagnostic only: time box writes and copies; use the replay pipelines as forced-clear
  controls at timer frame numbers 1 and 2 modulo 4, ordinary walk-all at 0 and 3. Not an acceptance build.
- 2026-12-12 CI 49016429751 passed Linux, failed the Windows cross-build. Scoped the probe counter size to
  its GL users, verified by local Windows cross-build, check and suite. No second CI dispatch.
- 2026-12-12 Local suite passed after a STATE edit during the first rebuild invalidated its checkout stamp;
  reran with the checkout held fixed. JUnit confirmed the criteria and both round regressions.
- 2026-12-12 The suite exposed `frames_name` unbound in the measurement glue after the exposure gate was added.
  `frames_judge` now passes its run name to `frames_gates` instead of relying on `frames_run`’s global. Check
  passed again (18/60 s); all six local software light checks passed.
- 2026-12-12 Encoded the approved exact-name round and ordinary terrain share, without adding a single-visit gate.
  `mise run check` passed (25/60 s); local suite follows it. No new reference-machine visits.
- 2026-12-12 Merged main before encoding the approved beam-limits sheet; kept both world bench descriptions.
- 2026-12-12 Step 2: ordinary beam exposure recorded on the baseline, exact shader skip and same-frame replay
  built and checked locally; timed comparison pending.
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 walk-all measured on the reference machine (frame run, 0/1/7 beams, two rounds): one beam terrain p99 7.42-7.68 ms of 7, seven beams GPU p99 34.8-35.3 of 14; misses, gated awaiting owner (drive-calls/2026-12-11-beam)
- 2026-12-11 owner (sheet beam, beam-walk): core-then-measure
- 2026-12-11 the cone light in the core (`world::cone`): the model, `LightShape::Cone` and its refusals, the opacity box with a coarse level a bit a 4-voxel block, its walk crossing a clear block in one move, tested equal to the world's walk
- 2026-12-11 the beam in the replica (`replica::beams`): its pose told with the frame, its box built by cone jobs (two out at most, two buffers a light slot) around the eye's voxel and published with it; tested turning in place, moving within and across voxels, a late box dropped, a third beam waiting
- 2026-12-11 the beam drawn: `mork_core_beams` (pose and box a slot, boxes new with the light slots' changes), the client's mirror of the boxes (`client/src/beams.c`) and the terrain's walk through them, ported from `OpacityBox::walk`; the measurement's set (`content/sets/beam.jsonnet`, the flashlight in the kit's second slot, not base's) and runs (`frame-beam`, `frame-beam-glow`)
- 2026-12-11 the walk on real boxes measured on the reference machine (eight runs counterbalanced; probes of 8-voxel blocks, of no walk and of a 12 m range): beam terrain p99 7.49-7.74 ms of 7, glowstick 4.80-5.25; misses by 0.5-0.75 ms, gated awaiting owner (drive-calls/2026-12-11-beam-measured)
- 2026-12-11 code review (pi, anthropic/claude-fable-5-2): a box built for a voxel the eye has gone back out of is dropped, tested; the walk's reciprocal `precise`; the rest to Harvest
- 2026-12-11 main merged in (fog-soften, sector-cull, pump-worst, no-display-refused, review-40-fixes): the terrain draw binds the beams' uniforms and draws the sector cull's runs; the window build keeps `beams` beside the headless `camera_view`; `frame-beam` and `frame-beam-glow` join main's drawn runs, evidence included
- 2026-12-11 merged to main (branch CI 48872131371 on task/beam-sync; check and the suite at the merge, 93 s of 151); held for the owner's call on drive-calls/2026-12-11-beam-measured
- 2026-12-12 owner (2026-12-12, beam-measured sheet): How do we close the beam's last 0.5 to 0.75 ms? = find-the-cost: one bounded round of probes on the walk, then decide; the walk keeps one way of drawing every beam, equal to the sim's, and no beam is drawn through a wall
- 2026-12-12 opacity box (`world::cone`): packed each 4-voxel block's 64 bits as eight 2-voxel sub-block bytes (zero extra words, zero extra storage reads) and added the 2-voxel middle level to `OpacityBox::walk`, tested equal to the sim's walk across 4-voxel, 2-voxel and 1-voxel steps
- 2026-12-12 walk probes (`MORK_BEAM_WALK=default|off|lean`): added `off` (walk and beam path compiled out of `TERRAIN_FS`) and `lean` (fewer live values, no dynamic indexing, 2-voxel middle level), forwarded by `scripts/deploy.sh`; proved `default` == `lean` pixel-for-pixel on a still beam shot and `glow` never-darker check passing on all three variants
- 2026-12-12 walk probes measured on the reference machine: lean holds the 7 ms terrain share in every run, the walk's code has no detectable additional cost without a beam; owner: lean is the one walk
- 2026-12-12 the lean walk is the one walk: the `MORK_BEAM_WALK` switch, the `off` path and the old walk removed; the walk's cell (`OpacityBox::cell`) tested, the GLSL walk pinned by a Rust copy equal to `OpacityBox::walk`
- 2026-12-12 coder started on task/beam-probes: walk compiled out, leaner walk
- 2026-12-12 owner (2026-12-12, beam-share): measure-first, asking whether coarse terrain can move nearer
- 2026-12-12 owner (2026-12-12, beam-round): own-beam = two-walks
- 2026-12-12 owner (2026-12-12, beam-round): light-contract = amend (D-YFHP4XFISQ2KNXGW's brighter coarse rule and D-ZS43UVPNS5JBWJAV's per-pixel walk for every beam, both to the branch's rules)
- 2026-12-12 owner (2026-12-12, beam-round): many-beams = cheap-remote (a cheaper path for others' beams that keeps wall occlusion and never-darker)
- 2026-12-12 owner (2026-12-12, beam-round): coarse-distance = visual-ab (shots at 48 and 32 first)
- 2026-12-12 owner (2026-12-12, beam-occlusion): walk-all, every beam occluded by the per-pixel walk, provisionally: no exception to the terrain budget, so the many-beam miss stays open (D-ZS43UVPNS5JBWJAV amended on it)
- 2026-12-12 the beam count probe built (`--beam-probe`, run `frame-beams-probe`, `client/src/beam_probe*.{c,h}`): a diagnostic, kept out of the shipping shaders, bindings and acceptance runs; its counts decide which of the two cull opportunities, if either, is worth building (`DESIGN.md` `## Remote beams`, step 1)
- 2026-12-12 coarse-look-48 and coarse-look-32 (software render, same viewpoints, daylight) shot to `/opt/coding/share/mork/beam-coarse/`; `DESIGN.md` `## Remote beams` written, recommending counts first, then an exact cull, with a lit mask only as an exploration; for review before any build
- 2026-12-12 probe review fixes: early fragment tests, own actor by slot, coarse diagnostic, carried maxima and per-side histograms, unsupported backend refusal, barrier before every slot reuse, timer-independent windows and shared bin formula. Local proof in Evidence; not deployed.
- 2026-12-12 step 1 deployed P1 C1 P2 C2, four valid diagnostics; counts favour timing the shader skip on both workloads.
- 2026-12-12 step 2 review: independent occluders at eight and full shader capacity, guard limits and exposure gate scope checked before timing.
- 2026-12-12 owner: coarse-look keep-48 (beam-coarse/beam-coarse.ask.json).
- 2026-12-12 ordinary comparison: all 24 valid; skip fails both many-beam shares and own terrain.
- 2026-12-12 restored walk-all, dropping the selector and its Rust model, retaining exposure and same-frame fixtures.
- 2026-12-12 measured remote-clear on 395ccaea2a, eight valid diagnostics; removed the invalid variant.
- 2026-12-12 owner (beam-many sheet): engineer-first, one bounded measured round before any compromise
- 2026-12-12 added deployment-only cost probes; zero beams after exposure recording, or force all or only remote walks clear.
- 2026-12-12 removed the split probes after 16 valid runs and one gate miss; paired-read trial with unchanged replay reference.
- 2026-12-12 paired read matched replay but failed both budgets; removed after eight valid runs. Engineering round complete, no change to gameplay or limits.
- 2026-12-12 Bounded round done (1365c624..0334fa1f): no credible fit; paired reads trial 0/4, removed. Compromise sheet raised.
- 2026-12-12 owner: accept-slower for many flashlights; limits for that scene to be proposed, then approved.
- 2026-12-12 eight valid ordinary visits at f7192b1ca3, one incomplete deploy replaced; proposed 24/27 ms only for `frame-beams`, pending independent review and owner sheet.
- 2026-12-12 owner: frame-beams limits 24/27 ms, three of four; revisit on change.
- 2026-12-12 final review: discard withdrawn requests, prioritize the own beam, add own/coarse evidence,
  retire the count probe and self-comparison, and refuse zero GPU limits.
- 2026-12-12 b364edf0 passed all three CI jobs (49022812562); no change to GPU traversal or the approved limits.
- 2026-12-12 phase execute → finalize
- 2026-12-12 verified all seven criteria against Evidence:
  - Measured first: two night rounds at 0/1/7 beams missed the ordinary share; the owner saw the miss before real boxes were built.
  - Cone: 17 world cases passed, plus replica turns, motion within and across voxels, chunk crossing and late delivery.
  - Inputs: pending chunk and column tops, pinned release and streaming replacements under outstanding jobs passed.
  - Visibility: `every_client_sees_a_change_of_hand` passed with `the_flashlight_wielded_is_seen_by_every_client`.
  - Never darker: both views of all four own/watched, near/coarse sets passed with zero darker pixels, including coarse hits.
  - CI 49022812562 passed linux, windows and windows-run on the final fixes b364edf0.
  - Perf: paired occlusion means 1.339/0.794 ms per listed beam at one/eight; box bytes, transfers and cone query bench recorded above. Both ordinary four-visit rounds met the owner's frame-beams limits. Handed off to slice/night.
