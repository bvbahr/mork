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
Being measured (gpc21:/opt/coding/share/mork/briefs/rough-crowd-measure.md): the bench on steps of 0.5 m, five runs beside five on the flat one. The figures decide whether anything has to be made cheaper.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
