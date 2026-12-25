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

## Next
DESIGN.md holds the second round's lists, the owner's answers (section 7), the three round-3 mends (steep-ground crag rocks, unblended rocks/dead/treeline to stop border spill, no slope crown lifting), fresh 8-seed counts across all three rounds, the exact rule on the shelf (`woods-and-rocks/rule.rs.txt`), and the breakdown of what has to be built as work of its own (section 8).

1. Owner look at the round-3 side-by-side pictures (`woods-and-rocks/round-3/`) before promoting `MORK_LOOK_WOOD=round3` to the trial's default.
2. The obstacles' design as work of its own (section 8, item 2), shown to the horde's lead before anything is built.

## Evidence
- The trial: `trial/woods` at `e356bd523` (round 3 under `MORK_LOOK_WOOD=round3`; round 2 stays the default of `play.sh woods` from `0435ea392`, never merged). `client/look/play.sh woods list` names its places. Round-2 pictures and films: `woods-and-rocks/`; round-3 warm-day comparisons: `woods-and-rocks/round-3/`; exact rule: `woods-and-rocks/rule.rs.txt`.
- Round-2 rule parity: a reviewer compared `plants.rs` with `rule.rs.txt` step by step (`woods-and-rocks/sheet-review.md`). Round-3 rule checks over 144 squares (`core/examples/woods_count.rs`, 8 seeds × 2 regions, 151 km², `PLOT_MARGIN = 11`): 2,507 lone buildings, 0 of 1,539,916 near pairs too close (min 2.00 m small, 4.00 m with large), 0 of 128 square/region corner cells differing.
- Round-3 mends against pre-written falsification marks (8 seeds, 151 km²):
  - Crags rocks on slopes (`rock: 24`, `steep: 232`, ramp 8–25°): 25–45° vs <8° large rocks/ha rose from 2.0× (46.0 vs 22.9) to 10.0× (59.0 vs 5.9; mark ≥ 3×); at 11–13° a large rock stands every 18.9 m (28.0/ha; mark ≤ 20 m; was 22.4 m).
  - No border spill (only wood cover `edge`, `thick`, `lone` blends; `rock`, `steep`, `dead`, `line` follow nearest country): ≥ 64 m inside hills from the 50 % share contour, rock excess over hills' own numbers dropped from +142 % (+573 % / +724 % beside crags) to +0.0 % / +0.0 % (mark ≤ +10 %); hills wood/trees changed 0.0 % (within the 10 % guardrail); mountains treeline above 115 m dropped from 18.3 to 0.0 trees/ha.
  - Slope crowns unlifted: round-2 lifting reduced people hidden by boughs at 25 m by only 17 % (mark: half); round-3 side-by-side pictures (`hill-wood-slope-warm-day.png`, `slope-people-uphill-warm-day.png`) keep uphill/downhill slopes open and both staged people visible, at the cost of near uphill boughs sitting ~0.8–1 m lower.
- Crags, mountains, hills and gullies were told apart 8 times of 8 in round 2 by the author and sheet reviewer; round 3 keeps the same country lists and makes crags/hills borders cleaner while raising mountains' unblended dead share (46 % → 62 %).
- Not measured: GPU draw cost on the reference machine. Thickest 102° view (3-form actual kinds from `plants.bin`): 46,400 triangles in farmland (`leaf` far form is 47 tris) and 43,700 in wooded hills (360° 2-form trial max: 113,400 farmland, 104,100 hills; round-2 trial reported 82,698 in its view).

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
