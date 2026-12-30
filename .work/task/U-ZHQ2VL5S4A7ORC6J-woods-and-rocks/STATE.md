---
phase: execute
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - A reviewed design says by what rule trees, bushes and rocks stand in each kind of country from the seed alone, what they stop and hide, what a player can do to them, and what they cost client and server
  - Pictures from the map trial show every kind of country dressed by that rule, on foot and from a road, near and far, by day and by night, and the owner has said what they think of them
  - What the generator and the drawing have to build is written down as work of its own
---

# task/woods-and-rocks

## Purpose
Give the new map its trees, bushes and rocks: without them a correct hill looks empty, and "wooded hills" is so far only a name. They have to be settled before the generator is built, since a world that gets them later starts anew.

## Scope
In:
- where they stand: by country, slope and nearness to roads and places
- what they are in play: for a body, a zombie, a car, a shot, a zombie's sight and a player who wants wood
- how they are drawn from near to the end of the view, within the frame's budgets
- a trial on the map walk's client for the owner's eyes, never merged

Out:
- the relief itself: designed in slice/faceted-ground's DESIGN-map.md, and built with its generator
- the building of what is designed here: it goes with that generator, so that worlds start anew once
- grass and small growth without a body: milestone/own-art's look of the ground
- what wood or stone is worth, and tools for it: milestone/survival-loop

## Context & constraints
- The owner, 2026-12-23: gentle ground with steep regions to find (D-EMEOATUI2UBTABFN); faceted shapes, toned down (D-CY5FH4CY3BX7P2ZV); country, places and roads by the seed (D-TE7AWNQDQ62GY3AB).
- Terrain has 4 % to spare at the shipped view (B-4DRR7ZRHKC6N355G), and the new light wants that room too. So what woods cost has to be paid from somewhere that is named.
- A zombie walks straight at what has its attention and finds no way round (D-4CAVBY52XNUR55NB).
- The owner has walked in it, 2026-12-26 (sheet new-looks, drive-calls/2026-12-26-new-looks on the shelf):
  - Trees and rocks: mostly right, but "the "damage indicator" doesn't look good - try again". The growing patch of bare wood or fresh stone is to be drawn anew and shown to them.
  - An ordinary zombie does not break a boulder. Some boulders may then be a lasting refuge (H5 in DESIGN-obstacles.md), which needs another answer.
  - Everyone sees the damage that zombies and other players do to a plant, not only their own blows.

## Next
Piece 1 of `DESIGN-obstacles.md` stands on this branch and can be played: `mise run play-new-ground --fresh wood`, or `--fresh crags`. Trees and boulders stop players and zombies, near and far, are struck and felled by both, and stay felled. A struck tree breaks open on the side the blows come from, a struck rock cracks, a thin pale line marks the one aimed at, and everyone near sees everyone's blows (`PLAN-damage-look.md`).

1. The fix round after the owner's walk is built, all six findings of the code review of the damage look are repaired (`gpc21:/opt/coding/share/mork/damage-marks/built/code-review.md`), and so are the four small things the check of those repairs left. What is left of it: the owner's word on the pictures (`gpc21:/opt/coding/share/mork/damage-marks/built/pictures.md`).
2. Hordes come out on this ground (`task/hordes-on-facets`, in `task/building-plans` since e152b428e). One more test is wanted here: a horde over a wood, no member overlapping a plant.
3. `task/building-plans` has this branch at aedafa6b6: trees, houses and hordes stand in one world there, and work on trees goes on from it.
4. The list below, then piece 2 of `DESIGN-obstacles.md`, before main.

## Before main
- P7: the light check takes plants for actors, so a broken flashlight shader on trees slips through.
- Siege on facets with trees near timed on the reference machine (needs a set of its own and `MORK_WORLD_ALONE` passed on by `scripts/deploy.sh`).
- Flashlight on trees costs 1.6 ms (2.55 ms vs 0.97 ms day), worked out for every pixel; first try what the actors do, one walk from the lamp to each part.
- A pine's far form is much darker than its near one, so every tree changes colour at 26 m, not only a struck one. To be settled with the landscape's colours (U-H34GKYZNO6ATJNU3).
- The line about the plant aimed at stops some 10 cm above the ground. It is the plant drawn again 0.30 m behind itself, which at the foot is under the ground. Pushing the corners less there moved its end by a pixel or two; a push for each pixel would follow the ground, but gives up rejecting hidden pixels early for eight lit copies of the plant.
- A tree or rock beside a standing lamp is drawn without the lamp's light, darker than the sim, against D-DN5S2O3ILYK6OQWP. To be mended before the new trees go to main (B-NAHSDQL2HVUIB2QZ).
- A held break button lives on over a player put elsewhere by the server. Nothing does that to a living player yet; whoever adds a respawn or a teleport lets go of the button there.

## Evidence
- The trial: `trial/woods` at `6fff852e9` (mended round 3 under `MORK_LOOK_WOOD=round3`, un-offset control under `MORK_LOOK_WOOD=round3-hard`; round 2 stays the default of `play.sh woods` from `0435ea392`, never merged). `client/look/play.sh woods list` names its places. Round-2 pictures and films: `woods-and-rocks/`; mended round-3 warm-day comparisons (7 PNGs): `woods-and-rocks/round-3/`; exact rule: `woods-and-rocks/rule.rs.txt`.
- Rule & single-square evidence (`core/examples/woods_count.rs`, 8 seeds `1618033988749` and `5–11`, 16 regions, 144 squares, 151.0 km², `PLOT_MARGIN = 11`): 11,904,696 undirected near pairs (77,586 across 192 internal square borders, each plant queried from its own square's list), 0 too close (min 2.00 m small, 4.00 m with large); 87,081 plants within 16 m of those 192 seams checked against adjoining squares, giving 2,268 cross-square wall checks across 2,507 lone buildings (min clear 6.38 m, 0 violations), 0 place violations, and 0 adjoining-list yield violations (`adj.list.yields_spot`); 294,912 comparisons over the 292,608 border-strip cells of all 144 squares matched reversed-order vs forward and `column_plants` vs single-cell (0 differ). Round-2 rule parity was earlier checked step by step (`woods-and-rocks/sheet-review.md`).
- Round-3 mends against pre-written falsification marks (8 seeds, 151.0 km²), as the trial's tool counts them. The raw run is `woods-and-rocks/count-of-round-3.txt`, made again at `6fff852e9` after the check, since the first was not kept; the figures here come out the same, but for the crowns' 17 %, which it does not count. The check found the border step, the spill and the hiding not proven by it (DESIGN.md, section 8):
  - Approved interior shares preserved (independent `dead` draw `k >> 24 & 255`, live weights retuned; counted `>= 64 m` inside each country): max `|delta| = 1.62 pp` across dead shares and all live kinds `>= 10 %` (mark `<= 3 pp`; dead deltas within `±0.46 pp`). Mountains rocks restored to 95.3 small / 18.2 large per ha (`rock: 26`, `steep: 72`; round 2: 95.5 / 18.3). Gullies round-2 own-only control (`rock: 3`, `steep: 20`) gives 16.5 / 3.3 overall and 17.5 / 3.5 `>= 64 m` inside (vs 44.7 / 8.8 and 36.0 / 7.3 blended in round 2); round 3 gives 21.2 / 4.2. Hills guardrail: 49.9 % wood (0.0 %), 341.3 trees/ha (0.0 %), 5.4 m spacing (0.0 %), dead 12.5 → 12.2 %.
  - Softened border transition (cell-local `±15 m` offset `k >> 32..39` for `nearest_country`; only wood cover blends): on `>= 25°` ground across crags/hills borders in 8 m strips (2.1–2.8 ha/strip), large rocks/ha step `4.2, 1.9, 5.3, 26.6, 40.5, 51.4, 62.3, 50.6` — max adjacent drop 21.4 (46.0 % of 46.4 diff, mark `<= 50 %`; without offset `9.8 → 59.0` = 106.0 %). Extra cost: 2.72 mean `climate` draws per 4-cell column (4 max).
  - Crags rocks on slopes (`rock: 24`, `steep: 232`, 8–25° ramp rounding up; pure 2 m² facet areas): 25–45° (561.4 ha) vs `< 8°` (125.0 ha) large rocks/ha rose from 2.2× (48.3 vs 21.8) to 14.1× (65.0 vs 4.6; mark `>= 3×`); on 11–13° patches (110 patches, 45.1 ha) density-derived spacing is 18.9 m (27.9 large/ha, mark `<= 20 m`; round 2: 22.4 m). Mountains treeline (pure facet areas 1,337 / 423 / 183 ha): 64 / 32 / 0 trees/ha below 85 m, 85–115 m, `>= 115 m` (round 2: 64 / 49 / 18).
  - No border spill (exact 2D EDT `>= 64 m` inside hills with 96 m halo, rock-only control): `+0.0 % / +0.0 %` on 5,006.0 ha overall (3.72 small, 0.71 large/ha) and 109.0 ha near crags (5.09, 0.87/ha) vs round 2 `+141.7 %` and `+588.4 % / +722.2 %` (mark `<= +10 %`); synthetic 15 % crag spill self-test caught (`+296.5 % / +295.5 %` overall, `+278.4 % / +352.6 %` near crags).
  - Slope crowns unlifted: round-2 lifting reduced people hidden by boughs at 25 m by 17 % (mark: half) and is removed.
- Visual checks at full size (`woods-and-rocks/round-3/`, warm day): `crags-warm-day.png` shows barer flat floors and richly studded steep flanks with matching foreground pines; `hills-beside-crags-warm-day.png` clears spilled crag boulders from the hills clearing; `mountains-warm-day.png` keeps the foreground ridge spire live and preserves the valley's live/dead mix (slightly fewer flat-ridge rocks; per-cell kind shuffle from independent `dead` bits); `gullies-warm-day.png` is noticeably barer of rocks than round 2 (which held spilled boulders) with the same sparse dead-heavy trees; `hill-wood-slope-warm-day.png` and `slope-people-uphill-warm-day.png` keep slopes open and both staged people at 15 and 40 m visible while near crowns sit ~0.8–1 m lower (at `(3592, -8696)` near the hills/mountains border, the `±15 m` offset swaps one foreground crooked pine to a hill pine); `steep-crossing-warm-day.png` replaces the hard rock cut-off on the steep border flank with a feathered transition.
- Not measured: GPU/CPU timings on the reference machine. Section 4 thickest 102° 3-form views (actual kinds from `plants.bin`, per-kind `mid = full/2`, cameras saved in `DESIGN.md`): at 128 m, 36,900 tris in wooded hills (`s7 (9220, 9732) 120°`) and 31,100 in farmland; at 184 m, 54,400 in farmland (`s10 (-8572, -10236) 180°`, `leaf` far form is 47 tris) and 50,300 in hills (`s7 (9220, 9732) 90°`). Trial 360° 2-form bound (`FAR_BEYOND = 26 m`): 114,800 farmland, 107,600 hills.
- Reference-machine `frame-unsynced` runs at `45e275f1a` (2026-12-26, AMD VERDE / radeonsi, `governor performance`, 0.5–0.8 % other CPU, 0 untimed GPU frames):
  - `trial-new-ground-wood` (day, 3,767 frames, 572 instances / 20,964 tris / 11 draws): `gpu` p99 `4.80–4.83 ms`, `gpu-terrain` p99 `2.46–2.49 ms`, `gpu-plants` p99 `0.96–0.97 ms` (max `0.973 ms`), `frame` CPU p99 `0.87–0.88 ms`, wall p99 `5.70–5.76 ms`.
  - `trial-new-ground-wood-night-lit` (night, flashlight `1/1` beam on all 2,416 frames, 572 instances / 20,964 tris / 11 draws): `gpu` p99 `7.81–7.87 ms`, `gpu-terrain` p99 `3.94–3.97 ms`, `gpu-plants` p99 `2.53–2.55 ms` (max `2.552 ms`), `frame` CPU p99 `0.90 ms`, wall p99 `8.58–8.70 ms`.
  - `trial-new-ground-eyes` (day road, 4,698 frames, 3 instances / 110 tris / 2 draws): `gpu` p99 `3.74–3.78 ms`, `gpu-terrain` p99 `2.11–2.13 ms`, `gpu-plants` p99 `0.053 ms`, `frame` CPU p99 `0.74–0.75 ms`, wall p99 `4.74–4.80 ms`.
- Reference-machine `frame-unsynced` post-wound check at `02adaecdb` (2026-12-26, `governor performance`, 0.4 % other CPU, 0 untimed GPU frames):
  - `trial-new-ground-wood` (day, 3,766 frames, 572 instances / 20,964 tris / 11 draws): `gpu` p99 `4.80–4.86 ms` (mean `4.794 ms`), `gpu-terrain` p99 `2.46–2.47 ms`, `gpu-plants` p99 `0.976–0.983 ms` (max `0.984 ms`, mean `0.966 ms`; `+0.01 ms`, within `<= 1.02 ms` budget), `frame` CPU p99 `0.85–0.86 ms`, wall p99 `5.70–5.76 ms`.
- The damage look on the reference machine (2026-12-27, AMD VERDE, 0.1–0.6 % other CPU, 0 untimed GPU frames). All p99, in ms; the marks set beforehand are met. The struck views have one plant with the pale line in every frame:

  | view | commit | `gpu` | `gpu-terrain` | `gpu-plants` | mark |
  |---|---|---|---|---|---|
  | `trial-new-ground-wood`, unhurt, day | `9621bf49d` | 4.74–4.80 | 2.43–2.46 | 0.94–0.95 | plants 0.98 |
  | the same, night with the flashlight | `9621bf49d` | 7.81–7.83 | 3.97–4.00 | 2.46–2.50 | plants 2.55 |
  | `frame-struck-near` (a pine and a boulder at arm's length) | `9621bf49d` | 4.48–4.54 | 2.08–2.10 | 1.02 | frame 14, terrain 7 |
  | `frame-struck-near-night` | `9621bf49d` | 4.80–4.85 | 2.05–2.08 | 1.36–1.38 | frame 14, terrain 7 |
  | `frame-struck-wood` (64 struck, the most a client draws broken) | `c3dfa456a` | 5.31–5.38 | 2.43–2.46 | 1.54–1.55 | frame 14, terrain 7 |
  | `frame-struck-wood-night` | `c3dfa456a` | 8.32–8.45 | 3.94–3.97 | 3.10–3.13 | frame 14, terrain 7 |

  - The two commits differ in the cracks of rocks of several stones only; the generator gives the boulder the same number of cracks in both. Frame CPU p99 is 0.83–0.91 ms in all six.
  - After the review's repairs, at `03d6bf233`, by day: `frame-struck-near` 4.48–4.54 / 2.08–2.11 / 1.02 and `frame-struck-wood` 5.38–5.40 / 2.46–2.47 / 1.54–1.55, 0.4 and 1.0 % other CPU. The renderer itself now counts what it draws: 2 and 64 struck and the line, in each of 4,003 and 3,407 frames.
  - 64 struck trees cost 0.6 ms more by day and by night than the same wood unhurt, with their full shape at every distance.
  - Nothing is cut at a blow, since the shapes are made at build time, so there is no such frame to time.
- Pictures of every kind at every stage, the aim line and a struck pine at 15, 30 and 60 m, day and night: `gpc21:/opt/coding/share/mork/damage-marks/built/pictures.md`.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: plants come from the seed and are not stored; a world keeps only which of them are gone
- [ ] decision: trees have bare trunks, and zombies and players both break trees and rocks from the start (the owner, 2026-12-25)
- [ ] learning: a crowd that walks straight sticks on square trunks and flows past round ones
- [ ] decision: a struck plant's shapes are made at build time and the client only picks one; the server tells stage and side, and saves neither (PLAN-damage-look.md, with what was turned down)
- [ ] perf: 64 struck trees in full shape cost 0.6 ms of GPU p99 over the same wood unhurt, day and night (Evidence); a blow costs no frame anything
