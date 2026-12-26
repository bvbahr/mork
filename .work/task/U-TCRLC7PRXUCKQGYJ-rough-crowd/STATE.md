---
phase: finalize
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - 'The near crowd of 256 in the player''s beam is measured on the reference machine on ground that steps by 0.5 m, five runs beside five on the flat bench: the actors'' GPU share, terrain''s and the whole frame''s.'
  - On that ground the actors take at most 4 ms of GPU time at p99, their share (D-CBCY4M2MH23FPM7A), or the owner has the figures and has ruled.
  - The edge of a wall's shadow on a zombie may be blocky or a little off, and nothing else in the picture changes; the owner has judged it from pictures and in motion beside today's.
---

# task/rough-crowd

## Purpose
A horde at night is met on real ground, and the player's beam on it is the dearest thing the crowd's drawing does. The share was only ever held on a flat roof, so nobody knows whether it holds in play.

## Scope
In: a bench of the lit near crowd on ground that steps, its figures on the reference machine, and what brings the actors back into their share if they pass it.
Out: the crowd's shading (mork-looks-1's light trial), the zombie's mesh (task/moving-zombie), the terrain's own cost.

## Context & constraints
- The claim is wrong if the median of five rough runs has the actors over 4 ms at p99, the whole GPU frame over 14 ms, or a main-thread system over 3 ms (set before measuring).
- The owner, 2026-12-25 (drive-calls/2026-12-24-lit-horde, `lit-horde-share`: `rougher-shadows`): the 4 ms stay, and rougher shadows on zombies are tried before the budget or the number of zombies is touched. Until then a change had to leave the picture as it was; now a wall's shadow on a zombie may be rougher.
- mork-looks-1, 2026-12-24: the new zombie will be another mesh, so a gain from a tighter box or less overdraw must not rest on today's proportions. Natural ground will slope once facets come, while what is built keeps its steps, so the shares of 52 and 33 % hold for today's ground only.
- Its light trial shades by facing in `client/src/actors_render.c` and is judged on the lit runs too: it wants the rough run's name once that is on main, and to see a change before it lands if it alters what a lit actor's pixel is handed.

### Origin
Promoted from backlog: B-ERESXMNNLW73RJRO A lit crowd on rough ground may pass the actors' share, and its overdraw is untouched

### Why
The lit near bench is flat and takes 3.77 of 4 ms. On 0.5 m steps the beam's walk is skipped for only 52 % of the zombies, on 1 m steps 33 %, and culling alone leaves 4.12 ms. Horde night is played on real ground.

### Notes
perf. Measure a rough-ground variant first. Levers not used: the crowd's overdraw (0.464 ms), and a tighter box than the sphere's.


## Next
Closes: every criterion is met by its evidence, the owner judged the look (`shadow-way`: limb-by-limb), and nothing is left to harvest.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1, df0966bb6 on the reference machine, five runs a bench in turn, p99: actors 3,552 to 3,583 us flat and 4,736 to 4,799 on 0.5 m steps (the claim is wrong), terrain 6.0 to 6.2 and 6.4 to 6.7 ms, whole GPU 11.0 to 11.2 and 12.5 to 12.8 of 14, main-thread systems under 0.8 ms. 256 drawn, 201 submitted in both. One run each on the steps: every fragment walks 4,928 to 4,991; every zombie proved from 0.5 m up 4,544 to 4,607; no fragment walks 2,848 to 2,866. A laid floor without steps 4,224 to 4,287: the old lit bench has no floor under most of its horde, so its figure was too good.
- Step 2, b0072bf8c on the reference machine, one run each on the steps, checked against the logs (gpc21:/scratch/agent1/mork-lead-1/rough/, folders t0, t1, t2, t12), p99: nearest first alone actors 4,544 to 4,607 us, proof from the lowest height that holds alone 4,480 to 4,543, both 4,288 to 4,351, so the 4,000 is MISSED and the ten paired runs were not made. Both: terrain 6,464 to 6,527, whole GPU 12,160 to 12,287 of 14, actors-upload 616 to 623. No walk 2,848 to 2,862, with it in the shader or compiled out, so its presence costs nothing and two draws would gain nothing. Of 201 submitted 82 to 89 are proved (54 to 72 before). check, analysis and 2,298 tests pass; the suite took 165 s on the loaded build host. No picture comparison has been made of it, and no review.
- Correction, 2026-12-24 (seen by mork-looks-1, checked in tools/harness/src/trial/logs.rs and the logs): the judged share is gpu-actors plus gpu-upload, whose p99 is 190 to 197 us in every run. So on that ground it is 4,994 us before (the highest) and 4,542 with both changes, a miss of 542 and not 351; the flat bench is at 3,780. mork-looks-1's light cannot win any of it back, as none of it is in these figures.
- The picture, 2026-12-24 (gpc21:/scratch/agent1/mork-lead-1/rough/, folders rig2-1 to rig2-3, checked against the logs): each frame drawn both ways from the same state on the reference machine and compared byte for byte. The proof from the lowest height changes no pixel in 949 frames on the steps, 1,017 on the flat bench and 823 on the steps with two beams, with 85 to 94 actors proved a frame at the mean; the same frames with every walk skipped differ in all of those, so the comparison sees a wrong skip. Nearest first changes 1 to 5 single pixels in 167, 201 and 148 of the frames, where two bodies meet at equal depth and the last one drawn wins (LESS_EQUAL), as astra's review said (rough-crowd-review-result.md, its only finding). Neither pixel is the truer one, but the rule set before was not one pixel, so nearest first is taken out, though it saves about 0.19 ms.
- The firm figure, 2026-12-24 (f33c9a277, the proof from the lowest height without nearest first, five runs in turn with five of df0966bb6; gpc21:/scratch/agent1/mork-lead-1/rough/, folders tip-1 to -5 and base-1 to -5, checked against the logs), p99: the judged share, gpu-actors plus gpu-upload, 4,711 to 4,738 us, median 4,728, against 4,992 to 4,996. So it is 266 us cheaper and still 728 over the 4,000. Terrain 6,515 to 6,591, whole GPU 12,415 to 12,487 of 14,000, no main-thread system over 1 ms but the whole frame's 2.0, actors-upload up from 475 to 511 to 591 to 631. check, analysis and the suite's 2,298 tests pass (161 s on the loaded build host).
- The stepped ground after its fix round, 2026-12-25 (fec339d00, five runs in a row on rob1; gpc21:/scratch/agent1/mork-lead-1/rough/, folders fix-1 to -5, checked against the logs), p99: the judged share 4,725 to 4,737 us, median 4,734, so the 4.7 ms on the owner's sheet stands; terrain 6,450 to 6,591, whole GPU 12,287 to 12,415. Every actor now stands on its step in the frame it crosses it (a_crowd_walking_over_steps_stands_on_them_in_every_frame, which fails on f33c9a277), and worldgen without stepped ground pays one check a chunk column and one a chunk. The flat bench with the lower proof, one run of f33c9a277: 3,327 + 191 us, against 3.78 ms before.
- Rougher shadows, 2026-12-25, task/rough-crowd-shadows b7f1da3ed (A 9f62cb064, B c71fd8549, C b7f1da3ed) on rob1, crowd-d256-night-near-lit-rough, p99 ms, limit 4 for the actors on the GPU and 3 for ActorsUpload. One flashlight: today 4.73 to 4.74 and 0.58 to 0.61 (five runs), B 3.40 and 0.96 (one), C 3.37 to 3.40 and 0.94 to 0.96 (five). Eight: today 20.93 and 2.69 (one), B 3.86 to 3.98 and 5.89 to 6.08, C 3.82 to 3.92 and 5.95 to 6.08 (five each): over the 3. A is out by its looks. Clips and stills: gpc21:/opt/coding/share/mork/drive-calls/2026-12-25-shadows.
- The review of way C, 2026-12-26 (limb-shadows-review-result.md, limb-shadows-verify-result.md among the shelf's briefs; read, not run): five findings, all mended at de96bc234 and confirmed. The verification adds one it calls high and one medium. The lead checked both against the code and rules them below medium, since neither has a cost today: the pool's shade entry is public, but only the core calls it (main's own submit is as open), and a light check beside shading on workers, which the launcher refuses. Both possibilities are taken out with the first build.
- Limb by limb on workers, 2026-12-26, task/limb-shadows 6c59b1c3d on rob1, five runs each on the stepped bench (gpc21:/scratch/agent1/mork-lead-1/limb/runs/, one-1 to -5 and eight-1 to -5), p99, medians. One flashlight: the actors' share 3.07 ms of 4 (2.88 drawing, 0.19 upload), ActorsUpload 0.31 ms of 3, whole GPU 10.9 of 14, terrain 6.6 of 7. Eight: 3.68 ms (3.68 to 3.78) and ActorsUpload 0.45. The bounds, written before the runs, hold. Eight flashlights on the ground itself take 18 to 21 ms for the terrain, which this leaves as it was.
- The gate of the merge, 2026-12-26, on task/limb-shadows a17fe1c0f with main's code of 205da0fe3 joined in: check 14 s, analysis 22 s, the named suite 3 of 3 on the build host, and the counted suite run 140 s of 158 on the measuring host, performance, other processes 2.9 %.
- Review 97's two findings in the code are mended on main (be2c73e30). Tests on 25675b5ea, the same code: check, analysis, suite-named, the counted suite at 138 s of 158. A shader that reads the neighbouring limb fails glow-beam in three runs of three (714 to 725 darker pixels in `across`), and the three glow-beam sets pass with none; pictures judged by eye: the hidden half of the body stays dark.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
