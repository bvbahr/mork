---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - 'The near crowd of 256 in the player''s beam is measured on the reference machine on ground that steps by 0.5 m, five runs beside five on the flat bench: the actors'' GPU share, terrain''s and the whole frame''s.'
  - On that ground the actors take at most 4 ms of GPU time at p99, their share (D-CBCY4M2MH23FPM7A), or the owner has the figures and has ruled.
  - What makes it cheaper changes no picture that a player could tell apart, shown by the same frames drawn both ways.
---

# task/rough-crowd

## Purpose
A horde at night is met on real ground, and the player's beam on it is the dearest thing the crowd's drawing does. The share was only ever held on a flat roof, so nobody knows whether it holds in play.

## Scope
In: a bench of the lit near crowd on ground that steps, its figures on the reference machine, and what brings the actors back into their share if they pass it.
Out: the crowd's shading (mork-looks-1's light trial), the zombie's mesh (task/moving-zombie), the terrain's own cost.

## Context & constraints
- The claim is wrong if the median of five rough runs has the actors over 4 ms at p99, the whole GPU frame over 14 ms, or a main-thread system over 3 ms (set before measuring).
- mork-looks-1, 2026-12-24: the new zombie will be another mesh, so a gain from a tighter box or less overdraw must not rest on today's proportions. Natural ground will slope once facets come, while what is built keeps its steps, so the shares of 52 and 33 % hold for today's ground only.
- Its light trial shades by facing in `client/src/actors_render.c` and is judged on the lit runs too: it wants the rough run's name once that is on main, and to see a change before it lands if it alters what a lit actor's pixel is handed.

### Origin
Promoted from backlog: B-ERESXMNNLW73RJRO A lit crowd on rough ground may pass the actors' share, and its overdraw is untouched

### Why
The lit near bench is flat and takes 3.77 of 4 ms. On 0.5 m steps the beam's walk is skipped for only 52 % of the zombies, on 1 m steps 33 %, and culling alone leaves 4.12 ms. Horde night is played on real ground.

### Notes
perf. Measure a rough-ground variant first. Levers not used: the crowd's overdraw (0.464 ms), and a tighter box than the sphere's.


## Next
Nothing more is built: step 2 missed the actors' 4 ms by 0.3 ms. mork-looks-1 was asked first (2026-12-24) what its light can give way with; its answer goes, with the figures, on a sheet to the owner, who rules. Ways out so far: a lit crowd may have about 4.5 ms out of the 2 kept free (the whole frame holds, 12.3 of 14); the light gives way; or fewer or nearer-ending lit walks. If the two changes stay (b0072bf8c): the picture comparison on both benches and with two beams, five runs of each, astra's review, and the stepped ground becomes the lit bench.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1, df0966bb6 on the reference machine, five runs a bench in turn, p99: actors 3,552 to 3,583 us flat and 4,736 to 4,799 on 0.5 m steps (the claim is wrong), terrain 6.0 to 6.2 and 6.4 to 6.7 ms, whole GPU 11.0 to 11.2 and 12.5 to 12.8 of 14, main-thread systems under 0.8 ms. 256 drawn, 201 submitted in both. One run each on the steps: every fragment walks 4,928 to 4,991; every zombie proved from 0.5 m up 4,544 to 4,607; no fragment walks 2,848 to 2,866. A laid floor without steps 4,224 to 4,287: the old lit bench has no floor under most of its horde, so its figure was too good.
- Step 2, b0072bf8c on the reference machine, one run each on the steps, checked against the logs (gpc21:/scratch/agent1/mork-lead-1/rough/, folders t0, t1, t2, t12), p99: nearest first alone actors 4,544 to 4,607 us, proof from the lowest height that holds alone 4,480 to 4,543, both 4,288 to 4,351, so the 4,000 is MISSED and the ten paired runs were not made. Both: terrain 6,464 to 6,527, whole GPU 12,160 to 12,287 of 14, actors-upload 616 to 623. No walk 2,848 to 2,862, with it in the shader or compiled out, so its presence costs nothing and two draws would gain nothing. Of 201 submitted 82 to 89 are proved (54 to 72 before). check, analysis and 2,298 tests pass; the suite took 165 s on the loaded build host. No picture comparison has been made of it, and no review.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
