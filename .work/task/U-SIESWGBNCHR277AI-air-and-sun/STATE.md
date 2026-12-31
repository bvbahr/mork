---
phase: execute
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - The shipped client draws the sun from the day cycle, shade by facing, a sky, haze in the sky's colour and the tone curve, by day, dusk and night, and the owner has judged it in play
  - The picture is never darker than the sim's light where the never-darker check looks, and the owner finds zombies in a played night at the distances where they matter
  - On the reference machine at the measured view terrain with the sky stays within 7 ms GPU p99, the window's pass within 2.5 ms in a 1920x1080 window and the whole frame within 14 ms with the horde's crowd in view, and the shipped view's figures are reported beside it
  - The warm, halfway and cold states of the look's ambience are content, and a mod adds a state without a code change
---

# task/air-and-sun

## Purpose
Give the shipped game the look's light: a sun that follows the day, shade by facing, a sky with clouds and stars, haze in the sky's colour and a tone curve, by day, dusk and night. It goes to main together with the houses, after the new ground (D-T6FSI57Y5MLYEZMS).

## Scope
In:
- the sun's and the moon's direction from the day cycle, shade by facing on everything drawn: ground, blocks, slanted blocks, trim, trees and rocks, figures
- a sky with a gradient, clouds and stars, and haze in the sky's colour in place of today's fog
- the tone curve, inside the draw that scales the world to the window
- the ambience's states as content, and one of them shown at a time
- timers for the sky and for what comes after the world

Out:
- what drives the ambience in play, and how it moves between states: a call of its own for the owner, once the states can be seen in play
- surfaces, sun shadow, grass, bloom and the models, which come after in task/look-study's order
- shade where things meet the ground (B-OWPXBYD46VLIJD76) and the backdrop of hills (B-3VLDGTE35C5JTYEF): after the trial, PLAN.md, part C
- the landscape's and the houses' colours, which the owner chooses apart: the rock is sandy, and the trial shows today's grass, dirt and trees and the dry ones (D-VXNGHFJ6V2PGBVJN)
- any change of what a zombie sees: the sim's light stays as it is

## Context & constraints
- The look is chosen (D-CY5FH4CY3BX7P2ZV): faceted shapes, with warm, halfway and cold as states of one ambience. How each part was drawn and what it cost is in task/look-study's DESIGN.md (U-KZHVP37SBDUUYH37); its code is on `origin/task/look-ground`, a trial that is never merged.
- The study's light took 1.3 ms of terrain's time and 3.4 ms outside it, at the median. With 1.3 ms of the latter being bloom, which is not in this unit. Some of the rest is waste named there: tone in a pass of its own, day and night both worked out for every pixel, stars at noon.
- What is tightest is close to a dressed house: 6.91 ms of terrain's 7 under its overhang with a flashlight, and three such views are over 7 already. The street at night has 1.70 free with the slate house everywhere. All figures are in DESIGN.md.
- Never-darker (D-DN5S2O3ILYK6OQWP), what fog may do (D-UHPLHWSKSBGO7K5L), the night's curve (D-POPK6KKQKG2YHS3Z) and its floor (D-XYRAJCMSOPZD7246) stand. A part of the look that cannot keep one of them goes to the owner and is not built round it.

## Next
The design was redone on 2026-12-27 for the branch where new ground, trees and houses stand together (435599294). It answers milestone/own-art's "The light's trial" point by point. Steps 1 and 2 are built and their proofs run (Evidence). Of the light, the sun, moon and shade (step 4) and the sky (step 5) are built and timed; the haze (step 6) is built and timed, and the tone (step 7) is built and timed, and step 8 runs: how zombies stand out, and the light in five pairs.

A review the same day had ten points (`gpc21:/opt/coding/share/mork/air-and-sun/design-review-2.md`). All ten were checked in the code. A second look (`design-verify-2.md`, beside it) found six of them settled and four in part, and asked for five corrections: the crown rule, the shade test on figures, the tone curve under other exponents, the haze's end colour, and the check's fail flags. They are in DESIGN.md and PLAN.md since, and the lead has yet to read them. The owner has six questions to answer.

The lead has read the settled design (2026-12-30): it stands, but it was written against 435599294, before the ground and the far houses went to main. So:

1. DESIGN.md and PLAN.md were checked against main at 1abc2a63 and corrected (2026-12-30, `gpc21:/opt/coding/share/mork/air-and-sun/design-check-3.md`). What the haze costs is still a guess.
2. Step 3, the views, is built (Evidence). **The pin is `a45b00543`**, before task/base-on-facets changes the base ground. Its own timed visits are taken in pairs with the light's build in step 8.
3. The light, steps 4 to 8, on `trial/light` from the pin, in a worktree of its own (`.claude/worktrees/light`). Never merged. The house's door leaf isn't waited for: it changes no light.
4. Shade where things meet the ground (B-OWPXBYD46VLIJD76) needs a unit of its own right after.

The window's span has 2.5 ms in a window of 1920×1080 (D-CBCY4M2MH23FPM7A) and takes 2.14 there in the town's street, so step 7 has about 0.36 for the tone.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1, timers (`a9c7db38f`). Reference machine, 9d88741ed and 3514cd60d in turn, five visits each. Rule fixed before: the new build's median of each old span lies within the old build's five. It does. Street at night, p99 in µs: frame 7190 to 7265, new 7227; terrain 5631 to 5695, new 5631; upload 60 to 62, new 61. Wood at night: frame 7679 to 7807, new 7743; terrain 3800 to 3903, new 3870; upload 50 to 52, new 51.
- New spans, p99 in ms, land and window: street at night 5.68 to 5.76 and 1.46 to 1.49; wood at night 6.34 to 6.40 and 1.36. One run each: street by day 3.69 and 1.46; street walked 4.16 and 1.49; wood by day 3.62 and 1.36; wood struck by day 4.22 and 1.36, by night 7.08 and 1.36; wall of cracks 4.03 and 1.33; the same wall uncracked 3.58 and 1.33 (frame 4.93); horde 2.75 and 1.34; shipped view 5.50 and 1.47. In a window of 1280×720. Frames are all under 14, the horde's 12.3. Two spans that are only reported are over: the wood struck by night, 7.08 beside 7, and the horde's figures with upload, 8.62 beside 4.
- New spans, p99 in ms, actors: none drawn in street and wood by night, 0; street walked 0.22; horde 8.45. Trees: street 0.06 by night and by day, walked 0.03; wood 2.53 by night, 0.94 by day; wood struck 1.55 by day and 3.23 by night; horde 0.55. The old build printed no span of trees, and its actors' span was 0 in every visit of the pairs, so for these two the comparison says nothing.
- Step 2, the trees' mark (`683ed6d61`, `3514cd60d`): `wood-light` judges 498,275 pixels of trees, 1,519 of them where nothing is held, none darker. `wood-light-beam` has 40,196 in the beam, none darker. `darkened-plants` and `darkened-plants-beam` fail the check, the latter for just those 40,196. Drawn in software here, at the measured view.
- The review of steps 1 and 2 (`gpc21:/opt/coding/share/mork/air-and-sun/steps-1-2-review.md`), all six points answered: a darkened run needs what its good run needs, and every darker pixel must be of the darkened part, with no other fault (`fe1fcec98`; the two older ones, terrain and actors, had the same hole); the mark is a word of its own beside the brightness (`11f4b37ef`); a tree in a chunk the server refused as far from the player is held to the open sky and counted by itself (`208831674`). With 315a29ff7 merged in, in software at the measured view: `wood-light`, `wood-light-beam`, `sky-day`, `glow`, `glow-roof` and `glow-beam-own-coarse` pass with no pixel darker, the woods with the figures above. The four darkened runs fail for their own part alone: 498,275 darker pixels of trees, 40,196 of trees in the beam, 2,636,508 of terrain, 13,913 of actors.
- The window's step, measured on throwaway builds of the client, never merged (reference machine, street at night, 1280×720, one visit each, one way throughout, p50 in ms: window, land, frame). Shipped 1.44, 5.68, 7.18; without UI 0.98, 6.10, 7.13; empty pass 0.01, 5.70, 5.77; scaled into a target of our own, no UI, 0.96, 6.13, 7.14; that and the window, no UI, 1.95, 6.18, 8.18. Shipped at 1920×1080: 2.10, 5.68, 7.85. So the step costs the frame 1.4 ms, nearly all of it the scaling, and the window's own buffer is not the slow part. Without UI some 0.5 ms moves into the trees' span, cause unknown: compare on and off by the whole frame. Twenty visits that changed the way from frame to frame, street and wood: nearest texel saves nothing, a tone curve in the scaling's shader adds at most 0.03 ms, at 1920×1080 too.
- Step 3, the views (`3c4b145d2`, `a45b00543`): eight places at noon, in the evening, at midnight and with a flashlight, and marks, rooms and a tunnel's mouth, 37 sets from one file (`content/sets/stills.ts`). `still-light <set>` judges one, `still-marks <set>` those with marks, `frame-unsynced <set>` times one. In software at the measured view: no pixel is darker than the sim in any; 35 pass. The tunnel's mouth fails for edges in the daylight on its floor (306 pairs at noon, 111 by flashlight) and for 27 % of its samples left unjudged: B-6DO6VXXXJZ2B7AKN, not this unit's. Cave and its mouth are the runs `sky-day-enclosed` and `glow-cave-day`. Pictures: `gpc21:/opt/coding/share/mork/air-and-sun/views/`.
- Left out of the views: a broken roof (no plan has one, and a run starts in a fresh world), a torch (there is none; a ceiling lamp stands in), the height with a flashlight (it reaches nothing). The mark on an aimed block shows only from the player's own eyes.
- The pin on the reference machine (`7a183200d`, the pin and records; 2026-12-30, one visit each, others' processor time at most 1.2 %), GPU p99 in ms, land (trees and terrain) of 7 and frame of 14. By flashlight: lane 5.95 and 7.38, street 5.27 and 6.77, farm 5.23 and 6.72, wood 4.44 and 5.81, crags 4.39 and 5.91, cross 4.03 and 5.57, slope 3.58 and 5.12. At noon: wood 2.81 and 4.21, height 2.46 and 4.10. `village-walk` passes: 3.36 of terrain, most of a frame 5.40. So the lane is the tightest still view, with 1.05 free, and trees no longer make the wood tight.
- Step 4, the shade of sun and moon (`trial/light` to `ec46285df`, `MORK_LIGHT=shade`). In software, by its coder: off, 37 views are pixel for pixel the pin's; on, surface, point, check line and light are the same; no pixel's shade is under the floor in three real states; each broken build made on purpose fails; the full suite passes in the shipped and the measured view. Pictures: `gpc21:/opt/coding/share/mork/air-and-sun/step-4/`, side by side in `step-4-overview/`.
- What it costs on the reference machine (2026-12-30, off, on, on, off per view, others' processor time at most 2.1 %), frame mean in ms: lane by flashlight 7.31 to 7.48, street by flashlight 6.71 to 6.91 (one off visit only: the other's build failed before it ran), street at noon 5.41 to 5.57, wood by flashlight 5.75 to 5.86, crags at noon 4.17 to 4.31. So 0.11 to 0.20 of the mark of 0.7 for the whole light, and the lane's land is at 6.14 of 7 at p99. Step 8 times it again in five pairs.
- Step 4's registers, as radeonsi says on the reference machine with the light on and off (2026-12-31; `glow-beam`, `still-marks-lit`, `yard-light-lamp`). The five large stages of terrain with everything lit hold what they held: 64 in four groups, 84 in three (twice), 72 and 80 in three. Every other large stage keeps its groups too. One small one of about 2.5 KB of code in `still-marks-lit` goes from 40 to 44, six groups to five; which it is was not looked up, and that view was not timed: step 8 times it. Haze has no room to spare: 64 and 84 are each the most their groups allow.
- Step 5, the sky (`trial/light` to `d65703099`; the words `sky` and `clouds` beside `shade`). In software, by its coder and not repeated by the lead: off, 16 of 16 views are the pin's; with `shade` alone 15 of 16 are step 4's, and in street noon the farthest chunk was missing in one run, which was put down to the loaded host and not traced; the check's pixels are untouched; pictures over a whole day follow the formula, worked out by a tool of its own; the sky changes by at most 5.6 of 255 in a minute of the day, at dawn; the full suite passes in both views. Then `caf09c0eb`: the sky stays light until the ground does, and a cloud dims the stars behind it. Pictures from before that: `gpc21:/opt/coding/share/mork/air-and-sun/step-5/`.
- What the sky costs on the reference machine (2026-12-31, `d65703099`, two visits a way, others' processor time at most 1.2 %), frame mean in ms, shade alone, then with sky and clouds: height at noon 4.19 to 4.33, height at night 4.19 to 4.39, street at noon 5.56 to 5.66, lane by flashlight 7.51 to 7.55. So 0.04 to 0.20, and with the shade 0.21 to 0.26 in lane and street, of the mark of 0.7. The lane's land is at 6.27 of 7 at p99, which leaves the haze 0.73. Terrain's span rises by more than the frame does (height at noon 0.42), since the window's falls by 0.28.
- Registers with the sky on (height at night): terrain's large stages hold 64 in four groups, 84 in three, 72 and 80 in three, as before.
- Step 6, the haze (`trial/light` to `d862aab0c`, the word `haze`, which needs `sky`). In software, by its coder and not repeated by the lead: off is the pin's in 18 views, and the words before it give their own builds' pictures; no terrain or plant pixel is off the formula by more than 2 of 255 in any state; ground that reaches the view's end meets the sky within 1 of 255, by day, dusk and night (74 before at noon); a closed room is black; the light check's surface, point and light are the same; both suites pass. Warm leaves .893, .795, .743 and .348 of a surface at 48, 80, 96 and 112 m. Figures: 139 pixels that stand still in two like runs are all on the formula, within .91 of 255. Of the street by flashlight, two like runs differ among themselves as the ordinary and the checked picture do. Pictures: `gpc21:/opt/coding/share/mork/air-and-sun/step-6/`.
- Registers with the haze on: terrain's five large stages hold 64, 84, 84, 72 and 80 as before, and the figures' pixel stages go from 68 to 72 and 60 to 64 in the same groups. The small stage of step 4 that went from 40 to 44 is probably the outline round an aimed plant, by its size.
- What the haze costs on the reference machine (2026-12-31, `d862aab0c`, two visits a way in the order off, on, on, off; others' processor time at most 1.8 %, and 12.5 % in one visit with haze of the lane and one of the horde, whose figures agree with their pair's), frame mean in ms, with sky and clouds, then with haze: lane by flashlight 7.56 to 7.69, wood by flashlight 5.92 to 6.15, street at noon 5.67 to 5.77, `horde-d256-night-lit` 4.61 to 4.56. The lane's land is at 6.44 of 7 at p99. Against the visits without light of step 4, on another build and day, the whole light so far takes some 0.4 of the mark of 0.7 in lane, wood and street; step 8 times that in pairs.
- Step 7, the tone (`trial/light` to `e626ec49e`, the words `tone` and, for the owner to compare, `no-darker`). In software, by its coder and not repeated by the lead: off is the pin's in 6 views; the curve is met to the pixel in every state, and nothing at or below moonlit white changes; the least a brightness keeps is .955; a shot equals the window at 1280×720 and has the tone once; the HUD is untouched, though its panels show the toned world through them; both suites pass, over their time on the loaded host. What is seen: with `tone` the evening's bluish road and sky turn nearly grey and the grass paler; with `no-darker` the road stays blue and the evening sky turns slightly violet. Pictures: `gpc21:/opt/coding/share/mork/air-and-sun/step-7/`.
- What the tone costs on the reference machine (2026-12-31, `e626ec49e`, two visits a way, others' processor time at most 1.1 %, and near 12 % in two visits whose figures agree with their pair's): in the town's street walked at 1920×1080 the window's span goes from 1.85 to 1.87 ms on the mean, 1.90 of 2.5 at p99, and to 1.88 with `no-darker`; the frame from 6.36 to 6.38. In the street at noon at 1280×720 nothing is to be seen.
- The dither (`c61370cdf`, the word `dither`, which needs `sky`) stands in the sky's own draw, half a step. No pixel but the sky's changes, none by more than one step of 255, and no edge shows where the haze ends in the sky.
- Step 8's views (`a4b6dd2d5`): `still-porch-lit`, `still-overhang-lit` and `still-friend-lit`, before a dressed house. They aren't the spots the records name, where the beam had to be turned by a change of the code: their times aren't to be set beside the old ones. The town's two further places at night are lane and cross.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: a tree or rock beside a standing lamp is drawn darker than the sim → B-NAHSDQL2HVUIB2QZ, and woods-and-rocks' "Before main"
- [x] backlog: the window's upload, scaling and UI take 1.33 to 1.49 ms p99 of the 1 ms they had on the reference machine → the owner's limit is 2.5 ms now (D-CBCY4M2MH23FPM7A)
