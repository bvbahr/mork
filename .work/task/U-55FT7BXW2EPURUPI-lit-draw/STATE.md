---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - What the actors' extra GPU time in the carried beam is spent on is isolated by measurement on the reference machine
  - On the reference machine, crowd-d256-night-near-lit draws the actors within 4.0 ms p99 of the GPU, and no other crowd or beam run gets slower beyond its noise
  - What the player sees is unchanged, shown by image comparison of lit and unlit views; any visible difference goes to the owner before merge
---

# task/lit-draw

## Purpose
A horde night is played with the lamp on the horde, and there drawing the zombies is over its share of the frame. This brings it back within the share without changing what the player sees.

## Scope
In: finding where the extra time goes; making the actors' draw cheaper in the beam (shader, draw order, what is submitted).
Out: changing the 4 ms share or the look of beam or zombies (the owner's); how dense the judged horde is (near-crowd); terrain's own cost.

## Context & constraints
The run crowd-d256-night-near-lit (task/lit-crowd) shows the cost; without the beam on them the same zombies take 3.62 ms. GPU time is judged on rob1 through `mise run deploy`. Earlier work on the terrain's beam walk is in L-PHS43FAQOWGSQ7D2, L-VCKWO74LT757ZCNY and L-6QFB4PLKSGGFDO3W.

### Origin
Promoted from backlog: B-NIKSHUZMLFODZ4J3 perf: a near horde in the lamp's light is over the actors' share of the frame

### Why
With the carried beam on a horde around the player, drawing the actors takes 4.95 ms (p99) of the GPU on the reference machine, against a limit of 4.0 (crowd-d256-night-near-lit at 569b85cd). Beside the beam it takes 3.62. A horde night is played in this frame, so rung 6 cannot hold its limits until this is mended or the owner moves the limit.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
perf. Before rung 6 judges its frame.
- The cost is thought to be the beam's walk for each lit pixel of a zombie; nobody has isolated it. Measure that first.
- Zombies behind the eye are drawn though nobody sees them; four in five of this horde stand in front, so leaving them out may not be enough.
- How dense a horde the frame must hold is with the owner (drive-calls/2026-12-22-near-horde of the shelf).


## Next
The verification of the one fix round (94c0d4a5) runs; then main in, CI, counted merge with the named suite, harvest. On a finding still open at medium or above, the change stops and is re-scoped.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- task/lit-draw 593f03bb, on the reference machine (2676164b, the same but for a test): the actors' share with the beam on a near crowd 4.953 -> 3.770 and 3.772 of 4 ms (criterion 2); unlit night 3.608 -> 3.023, day 3.672 -> 3.184, 256 far off unchanged, the own beam 1.892 -> 0.750. The experiment (criterion 1): the beams' walk 0.973, culling 0.779, overdraw 0.464, all shading 1.090. A rig drew the same frame both ways, 691 frames with no differing pixel (criterion 3). The price: the main thread's frame 4.48 -> 5.44 ms at p99 with the beam, of 8. The bench is flat: culling alone leaves 4.12, and the walk is proved clear for 52 % of the zombies on 0.5 m steps and 33 % on 1 m steps, so uneven ground may still pass 4 ms.

- The fix round, 94c0d4a5 (review: OPEN 4, all four answered), four runs on the reference machine: the actors' share 3.772 and 3.770 with the beam near, 3.177 by day, 1.328 at night, of 4 ms; the frame's CPU p99 at most 5.50 of 8. The boxes, proofs and writes are now a judged system, `actors-upload`, at most 1.80 of 3 ms. `check`, `analysis` and the suite pass (2016).
- `actors-pump` passed its 3 ms in any frame twice over the rounds, 3.097 (night-near-lit) and 3.242 (near, 4f2b8f3c); the four final runs hold it, at most 2.596. The change does not touch the pump, and single frames of 3.2 to 4.9 ms at 192 to 256 actors were measured before it (L-3JBCEEU4W7AHIAAA, L-3BRX7IV4VTFUCQIC). The cause is not found, and no parent run beside these went over.

## Harvest
- [ ] learning: proving the beam's walk clear changes no pixel, but what it saves falls with rough ground: all of the zombies on flat ground, 52 % on 0.5 m steps, 33 % on 1 m steps
- [ ] learning: a signed voxel index cast to `usize` can wrap into an empty range, which reads as "all open"
- [ ] backlog: the lit crowd's overdraw (0.464 ms), a cheaper box, and the measure on rough ground
- [ ] backlog: `Beam::point` subtracts chunks in i32 and overflows in a debug build at extreme chunks
- [ ] backlog: single frames of `actors-pump` over 3 ms with 256 near, their cause not found
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
