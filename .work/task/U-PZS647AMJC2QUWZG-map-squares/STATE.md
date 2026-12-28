---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - The work and the memory of any square of the map, for any seed and any content that loads, have a complete written bound, and a test counts that no square passes it
  - On the reference machine the worst square that can be built is worked out within the time the pace gives it, beside normal chunk generation; the pace and the wait are set from that
  - The same seed and content give the same square on every platform, in debug and release, out to the world's end, whichever square is asked for first, checked by hash
  - Countries, places, roads, tunnels and lone buildings follow content's keys, and content outside the ranges the bounds need is refused at load by name
  - Every tunnel's cover and floor hold on the final ground, against every link near by, and no road shapes a place that is not its own
---

# task/map-squares

## Purpose
The world's map, worked out from its seed: which country a place lies in, where places are, and the roads and tunnels between them. The rest of the generator waits for it, and its cost decides how long a player who joins waits for ground.

## Scope
In:
- a square of the map as a function of the seed, the content and the square's numbers: countries, places, links, roads, tunnels and lone buildings
- the depth of the natural ground at a node, from a square's list, since a tunnel's cover and floor are judged on it
- content's keys for all of that, and what is refused at load
- a complete bound of a square's work and memory, and the choices that make the worst square smaller
Out:
- chunks made from it, and anything drawn, walked or lit: slice/faceted-ground
- the sim's table of squares, who asks for them, and joining (slice/faceted-ground, DESIGN-map.md, "When a square is not ready"). What the pace has to be is settled here, and what to do about it there.
- streets in towns, bridges, and hollows other than tunnels

## Context & constraints
- The owner asked on 2026-12-24, in session, to drive "the map stuff in addition to the general looks". The slice's plan had nothing start before a body can move on facets. This part does not depend on how a body moves.
- DESIGN-map.md of slice/faceted-ground is what is built. Its rules came from the owner's answers (sheet map-design) and from a sketch, which is kept on proto/map-layout and never merged. The sketch says the rules most exactly, but it checks no content, picks kinds by their position, and overflowed far out in its first form.
- What is most likely wrong: the worst square. It is estimated at about a second on the build host, and the pace allows a third.
- Bit-exact on every platform (D-276Z5EFVMZJ73CIW), nothing allocated after start (D-PSG42SGCEEZ762OS), and no game's word in the core (D-3POLEMZNRYHNLS6C).
- It stays on a branch of its own until the slice lands, after the first version of bashing. Main's own generator is not touched.
- The test suite's room on main is nearly used up, so the tests' time is counted from the start.

## Next
The branches hold the current evidence of this unit; what stands here on main is older. The bends (step 2) are in task/building-plans since 51dceb332 (2026-12-27, WORLDGEN_VERSION 7). Step 4 is built, measured and reviewed, and is in task/building-plans at 29a12cbd8 (gate passed, 3299 tests; the decision on two threads, D-U34ZZSUJOSCJPX7D, comes to main with that branch). On the reference machine (logs in the shelf's `map-squares/step4/`) the worst batch, at the generator's own caps, takes 99.00 ms of 66.67 with one thread that makes squares, so one is not enough, and 94.21 ms of 133.33 with two, which are built. Ten kinds of its work fall short of their caps; with those scaled up it is reckoned at about 121 ms (`briefs/map-squares-step4-verify-astra.md`, with the lead's ruling). The dearest of the 32 real squares takes 16.04 ms at its slowest. A square of a content pack's towns still takes up to 550 ms (B-OYF7E2E7LV7L2ODN). The views that moved with the roads are measured anew (`new-ground/timing/moved-views.md` on the shelf): all within their limits but the lit horde's zombies, 8.4 ms of 4, which waits for the new zombie; task/roof-shape takes the town street. Roads as lines (`core/src/world/map/line.rs`, asked for by slice/spots) are in task/building-plans at 9eb6d0b95 (2026-12-28; gate passed, 3314 tests, and 2923 on the shipped view; the review found nothing at medium or above, `briefs/road-line-review-astra.md`). About 5 links of 100 have no road, and those give no line. The bends on flat land are pictured (2026-12-28, the shelf's `map-squares/bends/flat-land/`): a main road 22 m aside over 220 m and a lesser one 16 m aside, each from above and from the road. Nothing is left to build here; the unit closes when the new ground goes to main.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
