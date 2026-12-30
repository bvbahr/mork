---
phase: execute
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-21
success_criteria:
  - The owner has chosen a look toward Valheim's feel from frames the real client drew, sloped ground and an actor in one frame, by day and by night.
  - A decision says how mork's models are made and drawn, and whether skelly-assets' rigs, clips and composer outlive its models.
  - The chosen look's cost is judged on the reference machine against the terrain and actor budgets.
---

# task/look-study

## Purpose
Find what gives mork Valheim's feel, and what it costs, before a pipeline is built on a guess.

## Scope
In:
- which parts of the picture carry the feel (light, sky, fog, block surfaces, model shape and surface, post), each tried in the real client on a study branch
- frames for the owner to choose from, on a dert sheet the reviewer has read first
- the options for making mork's own models, with what each needs of rigs, clips and the composer

Out:
- anything merged to main: the study branch is thrown away, and the chosen parts are built as tasks of their own
- the pipeline and the models themselves

## Context & constraints
- Direction: D-CY5FH4CY3BX7P2ZV. The origin below was written before it, so where the two differ the decision holds: the models of skelly-assets are not part of the look.
- Slopes are not drawn on main yet (slice/ramps), so the study may fake them for its frames, and says so on the sheet.
- Milestone/own-art's constraints hold for whatever the study recommends.
- The owner's lead for the models (2026-12-21) is UAL's rig, "because that rig has many animations already": the leading candidate, tested rather than assumed. The Standard file skelly-assets vendors has one skin of 65 joints and 43 clips, CC0 by its README. mork reads neither glTF skeletons nor glTF clips today, and D-L5Z3CAXLHO5IQNRE's refusal of UAL rested on skelly's doll, so it is open again.

### Origin
Promoted from backlog: B-MDD5BEPLW3XSQSLL mork's own look: choose a style, then a style stage of our own over the skelly-assets source

### Why
The owner, 2026-12-21: mork uses skelly-assets, "but i think we should explore building an asset pipeline inside mork for mork's own stylistic approach".

What mork draws today does not read as one style. Measured at skelly-assets v0.16.0: terrain is flat-coloured half-metre blocks, the three mobs are voxels of 5 to 7 cm (about 2000 to 2800 triangles each), and the player's doll parts are mostly on a 6 mm grid. mork takes few models from the release (three mobs and the doll) but depends deeply on its rigs, clips and composer (D-BRIC4XEFD4VCJ7SO).

### Done-when
- The owner has chosen a style from looks drawn in the real client, terrain and actors in one frame, by day and by night.
- A decision says which of shape, rig, motion and look mork owns, and which stay skelly-assets'.
- The chosen look's cost is judged on the reference machine against the terrain and actor budgets.

### Notes
The lead's first take, not yet reviewed: skelly-assets keeps shape, rigs and clips, so the composer's fixtures still hold; mork owns a style stage (grain, palette, surface) and makes its own block surfaces. A full pipeline of our own would replace generators of about 70,000 lines. mobgen already takes a voxel size as an override; whether its shapes hold at a coarser grain is untested.

Terrain has about 1.5 of its 7 ms free at the shipped view (5.46 at p99 on main at d8aeb9d69, 2026-12-30). A look that adds cost per terrain pixel has to fit in that, and in the closer views by flashlight, which have less.

If the stage runs at load, a mod's model gets the look too, as actor LOD does (D-R37EWRSJYI4E3JIJ); if it runs at build, start-up pays nothing.


## Next
One criterion is open, whether skelly's rigs, clips and composer outlive its models, and it waits for task/moving-zombie (U-47SFLRCQGVHL33H7), not for an answer. On 2026-12-24 the owner said to build the zombie on UAL's motion, with nothing owed to the old one; D-7DNZCEYDB75XLWS6 leaves the last word to them once it moves in play. The open units on the ground, the air and the zombie still read DESIGN.md here, so what they need goes into their own documents before the harvest and the close.

The look is chosen: faceted shapes, with warm, halfway and cold as states of one ambience (D-CY5FH4CY3BX7P2ZV, amended). The owner said yes to all four groups of round three's sheet `look-things` (2026-12-23): clothes and packs, tools and weapons, buildings, the 1980s 4x4. The models are modules in `client/look/` on task/look-study (`gear`, `arms`, `buildings`, `vehicle`, stood together by `yard`), drawn by the real client on a clearing made nearly level.
All of it can be played from a checkout of task/look-ground (f7287379): `mise run build`, then `client/look/play.sh`, which lists what it can show. The owner asked for that on 2026-12-23 and has the commands.

1. The ground has left this task: the facets are the real ground, far hills too (D-BBQJOQ6UQIO44Q34), and the car has been driven over them. What comes next is slice/faceted-ground's (U-4BNMJ2AID7YTGCND), whose first step is a body's box and whose DESIGN-map.md says how maps are laid out, with their roads; ground left hanging has its slice (U-NKRKKR4ZQKDC7326).
2. How a building's blocks get the finish shown has left this task too: the owner said yes to all five questions on 2026-12-25, and task/wall-finish (U-HG42FPJ3L3D4QEKZ) has the design and builds it. The trial they saw is `trial/look-building-blocks` (a98f237e5, never merged): `client/look/play.sh rural-blocks` and `utility-blocks`. What the models are built from is ruled (D-7DNZCEYDB75XLWS6).
3. The look with its models is timed (Evidence, 2026-12-24): it fits without a crowd, and a crowd close by at night does not. What the new light saves (task/air-and-sun) and drawing only the models in view are the two places to win that back. No crowd has been timed together with the look.
4. Firearm and refined-hand model exploration is complete and paused for now (2026-12-26): the owner approved all four two-stage firearms (Remington 870, Colt M16A2, Izhmash AKM, HK MP5A3 — each keeping its 1:1 reference alongside its C4 stylized variant) and the revised ~13% smaller refined hands with relaxed trigger finger and two-piece articulated thumbs, unified on `study/mp5-opus` @ `d64f46922` (D-JRN5GJ7WUTY6N7QR), with all iteration learnings recorded in `## Harvest`.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 2026-12-22, the owner: the topology of the default map was never designed, ruled or agreed upon, and a much flatter world might make the work much easier. The records agree: D-QM2KRIGLVLWDQP7E rules that the shape numbers are content, and none rules the shape. The sheet's relief question asks it; it has no answer yet.
- The owner (sheet look-study, 2026-12-23): look = no option picked, "the direction is all right, but it needs to be more gritty and perhaps pixelly"; distant-ground = steps, "but maybe we can antialias the far terrain?"; models = code-ual; relief = mixed. The look itself is therefore not chosen yet.
- The owner, 2026-12-23, in session, on the next round: "'gritty and pixelly' might not be reflective of the direction", and "i think it'd be interesting to explore a direction where we'd be inspired by the low-poly type feel of Deep Rock Galactic while toning the colors down to make for a more gritty feel". Asked what draws them to it: "faceted shapes, no doubt - it's simple yet good looking". Warm and worn, or cold and bleak: "i think we should spike both and eyeball it". Whether it replaces Valheim, or Valheim's air and light stay over such shapes: "yes, the second one".
- Round two's first timing, 2026-12-23, `mise run deploy look-study frame` at 86c9579e, viewpoint `horizon` of `base`, no crowd and none of the study's figures; GPU mean in ms, whole frame / terrain: plain 4.8 / 3.2, round one's look 10.1 / 4.5, warm 17.0 / 11.4, cold 17.0 / 11.4, warm with `msaa` 20.6 / 13.3, warm with `smooth-edges` 18.5 / 11.4. At `near`, warm 21.5 / 17.4. The facets alone are 7.8 of terrain's 8.3 ms over plain; the shadows are 0.5 and bloom and tone 2.1 of the frame.
- Round two timed again, 2026-12-23, at 791c2b8b with the facets worked out once for the mesh, same command, GPU p99 in ms, whole frame / terrain, at `horizon`, `near`, `far` and `cave`: plain 5.6 / 3.2, 6.6 / 4.3, 6.3 / 3.9, 6.7 / 4.4; warm 10.8 / 6.9, 11.4 / 7.9, 11.3 / 7.7, 11.1 / 7.8; warm with `smooth-edges` 11.4 / 6.8, 12.3 / 7.9, not run, 11.8 / 7.8. Cold as warm. With `msaa` 15.0 / 9.2 at `horizon` and 16.1 / 10.6 at `near`, over the frame's 14. So the frame fits without actors, terrain is over its 7 at three of four viewpoints, and a crowd at its full 4 ms would put the frame at about 15 to 16. No run drew the study's figures or trees.
- The far terrain's anti-aliasing the owner asked about is answered: `smooth-edges` costs 0.6 to 0.9 ms of the frame and smooths near and far alike, `msaa` is finer and does not fit.

- The owner, 2026-12-23, on round two's sheet `look-facets`, no option picked: "This style I like far more than the previous! i think we can accommodate all variants by way of relaying different ambient effects, like temperature, level of hostility, and other such things".
- Round three, asked for the same day: "looks real good! I'd like to see a couple of examples of equipment and such / 1) worn stuff on the doll: backpacks, clothes and the like / 2) tools and weapons: a couple of different tools, melee weapons and firearms / 3) a couple of variants of buildings: utility type buildings and military/government type and rural/domiciles / 4) a 1980s range rover look/feel vehicle". Answered on the sheet `look-things` the same day: `yes` ("build on this") to all four, with "i'd like another pass on the firearms though, their proportions are a bit off. The revolver and the assault rifle are the worst" and, of the car, "looks good!". The reviewer had also found the tools and weapons weakest.
- The owner, 2026-12-23, on the sheet `look-firearms`: `close`, "the assault rifle's mag is too small given the proportions. It looks like a rifle that uses 556x45 ammo, but the mag is too small for that cartridge". It was 57 mm from front to back, as long as that round; it is 68 now, drawn 15 % larger like the rest of the gun (2524388a; picture `look-firearms/rifle-magazine.png` on the shelf).
- The owner, 2026-12-23, on the sheet `look-ground`: ground = `facets`, "but we should spike vehicles on the ground. Can we use rapier?"; steep = `50`; cuts = `rough`; building = `hanging`, "overall looks good; but we need to fix the ground left hanging in its own slice".
- The owner, 2026-12-23, on the sheet `rough-ground`: rough = no option picked, terrain of every kind and roads that are pleasant to drive on (quoted whole in D-NX5OKNFBX6N4WQQT); plan = `yes`, far hills in facets too, "let's also measure and see if there are choices we can make to improve performance"; ramps = `stop`.
- The look with its models, 2026-12-24: `mise run deploy look-study look-models` at 6b80ae44 (`trial/look-models-cost`, never merged), one run, measured view, on the clearing, no zombies and no players. GPU p99 in ms; the bound of 14 for the whole frame was set before the run. Whole log: `look-study/look-models-rob1.txt` on the shelf.

  | View | Whole frame: plain / look / look with models | Terrain with models | Models |
  |---|---|---|---|
  | all buildings, a car, four dressed figures, close | 4.0 / 8.1 / **10.5** | 4.0 | 2.4 |
  | the same from 30 m | 4.5 / 8.6 / **10.0** | 4.9 | 1.4 |
  | homes at night with a torch, close (the dearest view) | 4.8 / 9.6 / **11.2** | 5.0 | 1.6 |
  | every other scene | 4.0 to 4.8 / 7.8 to 8.8 / 8.6 to 9.8 | 3.7 to 5.0 | 0.5 to 1.6 |

  So the look with its models is not too dear by itself. **It has no room for the worst crowd:** 3.6 ms for zombies close by at night and 4.95 for lit ones (L-D3L6HAIUY6JI3WGC) make some 15 to 16 with the torch's view, and the cracks come on top. A crowd by day from 38 m, 1.28 ms, fits. These sums are worked out, not measured. The clearing is easy ground too: at the four viewpoints of round two the look took 10.8 to 11.4 without models.
  The models are the study's, each drawn whole in every frame, also when it is behind the camera.
- 2026-12-25, the owner (branch study/rem870 at 93376cfd4, reviewed read-only by astra): confirmed C4 (refined hand treatment + stylized firearm cross-sections at 1.0x length, keeping 1:1 blueprint specs as dimensional reference) as the firearm direction (D-JRN5GJ7WUTY6N7QR); next reference is the M16A2.
- 2026-12-25, the owner (branch study/m16a2-opus at 9b3511738, reviewed and verified read-only by astra): approved the C4 stylized Colt M16A2 (`M16A2_STYLIZED_SPEC`, 2,575 tris, 1.0x length at 1006 mm OAL), reaffirmed keeping all unstylized 1:1 reference models alongside their stylized variants for all models past, present, and future (D-JRN5GJ7WUTY6N7QR), and named AKM as next.
- 2026-12-25, the owner (comparing Neon `study/akm` vs Opus `study/akm-opus` @ `644d00bc5`): chose Opus's 1:1 AKM and ruled that Opus 5.6 alone does firearm/doll modelling going forward (D-JRN5GJ7WUTY6N7QR), requested ~10-15% smaller refined hands with a relaxed off-trigger index finger, and commissioned Stage 2 C4 AKM and Stage 1 1:1 HK MP5A3 in parallel.
- 2026-12-25 (branch `study/akm-opus` @ `bf03bcd23`, reviewed and verified `approve` read-only by astra): reduced `'refined'` bare hands by 13.2/13.3/12.5% (`203.0 x 41.6 x 91.0 mm`) and gloved hands by 13.8/14.8/13.3% (`214.9 x 49.4 x 99.8 mm`) while keeping `'default'` hands bit-identical across all 6 characters; extracted shared `seated()` to `arms.mjs`; retuned holds across AKM, M16A2, and Remington 870 (`>= +0.19 mm` separate index clearance from blade, guard, and receiver on all 12 holds, M16A2 right-palm gap `0.63-1.07 mm`); added Stage 2 `AKM_STYLIZED_SPEC` (`880.0 mm` OAL, `378.0 mm` sight radius, `72.0 mm` width +20%, `2,936` final tris, smooth Bakelite grip, `0` seam/sightline issues, 1:1 `AKM_SPEC` preserved bit-identically at `4a5b2cb583334349`, 22/22 audit steps passing). Awaiting owner review.
- 2026-12-25 (branch `study/mp5-opus` @ `64c3b214d`, based on shared refined-hands commit `a28af4613`, reviewed and verified `approve` read-only by astra): added Stage 1 1:1 HK MP5A3 reference (`MP5_SPEC`, `659.86 mm` OAL, `340.00 mm` sight radius, plate overlay IoU `0.9741` left / `0.9699` right, `3,491` final tris, annular 3-lug collar clearing full `24.00 mm` hollow bore, canted diopter sightline passing with `apertureMm >= corridorMm` check and `+25%` C4 widening probe at `3,466` tris, holds seated onto the revised smaller refined hands, `17/17` audit steps passing). Awaiting owner review before Stage 2 C4.
- 2026-12-26, the owner: approved Stage 2 C4 AKM (`study/akm-opus` @ `bf03bcd23`), approved Stage 1 1:1 HK MP5A3 (`study/mp5-opus` @ `64c3b214d`) to proceed to Stage 2 C4, and requested a two-piece thumb pass on the refined hands.
- 2026-12-26 (unified branch `study/mp5-opus` @ `d64f46922`, merging `bf03bcd23`, reviewed and verified `approve` read-only by astra after resolving F1–F5): split `'refined'` thumb onto UAL1's `thumb_01`/`thumb_02` bones in `gear.mjs` (preserving `'default'` hands across all 6 characters and legacy `holds()` rows bit-identically, `0` flickering facet pairs at rest and in all 16 holds × 6 characters, `thumb_01`/`02` hinge continuity `<= 0.0005 mm`); added symmetric `thumbPose: [flex, oppose, roll, bend]` and shared `sighted()` in `arms.mjs`; eliminated all thumb penetrations across all 16 refined holds (`rem870`, `m16a2`, `akm`, `mp5`, 1:1 & C4 — distal `thumb_02` strictly `+0.41..+1.30 mm` from grip/stock on right and `+0.44..+1.40 mm` from handguard/forend on left, `>= 3.58 mm` aimed gas-mask clearance, `0.000 mm` lens offset, `rem870MatrixHolds` supporting both bead and tactical ghost-ring specs); added Stage 2 C4 stylized HK MP5A3 (`MP5_STYLIZED_SPEC`, `658.94 mm` OAL, `62.45 mm` width `+22.9%`, `340.000 mm` sight radius, `2,800` final tris, `0/0/0/0` mesh defects, `0` floating solids, `0` seam leaks across 7 closed junctions / `80,137` probes, `24.00/24.00 mm` hollow bore, `auditMp5Sightline` passing with `2.310 mm` aperture, `mp5CompareBench`, `yard:mp5-c4`, `mp5-c4.bin`, strictly `>= +0.31 mm` clearance across all fingers/palms/thumbs on both C4 holds, 1:1 `MP5_SPEC` standalone mesh preserved bit-identically at `ae15d1306ba904da`; `60/60` audit steps / `601` checks passing).
- 2026-12-26, the owner (after `astra` approved the showcase & recommendations): approved both the two-piece refined thumb pass and Stage 2 C4 HK MP5A3 ("lgtm; keep" on both) on `study/mp5-opus` @ `d64f46922`, concluding model building for now.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the look mork builds, its parts and their order, once the owner has answered the sheet `look-study`
- [x] decision: mork's models are built from source to glTF and drawn rigid; a moving, layered zombie_1 on UAL's skeleton decides whether its rig and clips replace skelly's. D-L5Z3CAXLHO5IQNRE and D-BRIC4XEFD4VCJ7SO's fixtures stand until it has
- [ ] learning: in UAL1's free file only the pelvis is moved by any of the 43 clips, every other joint only turns, so its clips fit the core's pose form (one root, a rotation per bone) with nothing lost
- [ ] learning: the look as prototyped takes 14.3 to 14.5 ms p99 of the frame's 14 at the measured view with no crowd; at the median the sky is 1.2 ms of it, a full-size tone pass 0.9 and the bloom 1.3, together more than all it adds to terrain
- [ ] learning: a frame run that draws no actor exits 1 for the missing `timing gpu-actors` line, though its shots are whole
- [ ] learning: some 45,000 triangles of buildings, a car and dressed figures take 1.4 ms of the reference machine's GPU from 30 m and 2.4 close by, drawn whole and without culling
- [ ] perf: the look timed with its models on the reference machine; not done: with a crowd, on the harder ground of round two, at the shipped view
- [x] backlog: the world's relief as the owner chooses on the sheet, with trees and rocks in the same change of the generator, since each starts worlds anew
- [ ] backlog: a player in the sun's shade looks half hidden and is seen as in the open; the sim's light knows no sun
- [ ] learning: facets worked out in the vertex stage every frame made the look cost 8.3 ms of terrain's GPU time over plain on the reference machine, and 3.7 once a corner's place and a facet's plane were worked out once for the mesh, runs were culled by their facets' own directions and even ground had a shorter pixel stage
- [ ] learning: runs of quads that neither sky nor block light reaches take 0.9 ms of the faceted frame at `horizon` and 2.6 at `near` (`skip-dark`, a trial that is wrong where a dark cave is in view); what the plain client would gain was not measured
- [ ] backlog: leave out unlit runs of quads that no open air joins to the eye, measured in the plain client first; the trial `skip-dark` on task/look-study says what it may save
- [x] backlog: facets are only drawn; where the owner chooses them, walking, aim and collision must follow the drawn ground, which is sim work (D-BBQJOQ6UQIO44Q34)
- [ ] learning: the study's sun shadow is one height for each half-metre column, so what is placed there casts by filling its column near the ground, and must be left out of the map it is lit by itself, or an eave darkens its own wall
- [ ] backlog: clothing as separate pieces that can be mixed; the study's `gear.mjs` sizes most of them from the body (hats and the helmet are fixed), and no mix has been drawn
- [ ] backlog: at base's `cave` viewpoint the client never meshes 560 to 2,200 of the view's 27,225 chunks, the plain look too, as the study's settling counted; not looked into
- [x] decision: D-JRN5GJ7WUTY6N7QR — firearms are authored from 1:1 real-world references (kept permanently alongside stylized variants), then C4-stylized at 1.0x length with widened cross-sections beside refined doll hands, authored by Claude Opus 5.6 (xhigh) and reviewed read-only by the reviewer role
- [ ] learning: keeping firearms at 1.0x longitudinal length and sight radius while widening transverse cross-sections ~20–26% and omitting close-up micro-details (grip checkering that turns into a chessboard when thickened, selector pictograms, extra buttpad ribs/thread turns) cuts ~15–26% of triangles (Rem 870 `2,277 → 1,882`, M16A2 `3,492 → 2,575`, AKM `3,434 → 2,936`, MP5A3 `3,491 → 2,800`) and fits faceted dolls without oversized weapon reach; because length stays 1:1, the C4 upgrade reads strongest in 3/4, angled, front and top-down views rather than pure side profile
- [ ] learning: measuring firearm specs directly off reference photography catches brief inaccuracies before modelling (e.g. 35 mm AKM slant brake vs 45 mm briefed, 660 mm classic MP5A3 OAL with 340 mm sight radius vs 680–700 mm, forward-canted MP5 diopter drum); storing every transverse breadth and sight datum in declarative spec fields lets one builder emit both 1:1 and C4 variants (and tactical variants) with optional guards for omitted micro-details
- [ ] learning: closed-manifold firearm builders (`gunsmith.mjs`) cannot rely on directed-edge cancellation or outline-only checks — strict undirected edge counts (`fwd === 1 && rev === 1`), positive-volume rejection, and auditing the post-triangulation drawn mesh are needed because fan triangulation drops collinear points into T-junctions; likewise, `facet()`'s area-drop cutoff must match `finish()` or narrow bevel corners open up, circumscribed channels/troughs must clear inner tubes by polygon apothem rather than nominal radius, and `finish()`'s corner-and-midpoint burial culling drops long thin parts (e.g. an M16A2 gas tube) unless only the exposed bridge length is modelled
- [ ] learning: watertight per-solid manifold checks miss optical, bore, seam and floating-part defects — dedicated probes through the finished mesh are needed: ray + corridor sightline checks across full eye relief (`apertureMm >= corridorMm`, confirming both sights survive `finish()`), multi-angle seam probes across every closed sub-assembly junction, hollow-bore ray probes through muzzles and annular 3-lug/birdcage collars, and connected-component/embed checks (which caught a floating C4 M16A2 rear elevation drum inside its carry-handle window)
- [ ] learning: geometric audit probes need exact target surfaces and planted-fault controls or they pass silently — thumb proximity checked against the whole gun (`G.all`) lets a thumb hover near a receiver while missing its grip/handguard; pushing fingers 5.00 mm along the exact closest-point vector, opening each seam junction by 1.5 mm, and raising aimed guns 25 mm into the gas mask prove each probe detects real collisions
- [ ] learning: refining doll hands ~13% smaller (`203 × 42 × 91 mm` bare, `215 × 49 × 100 mm` gloved excluding thumb), rounding wrist caps and sloping knuckles (eliminating bent-wrist steps), relaxing the off-trigger index straight along receiver/guard, and splitting the thumb onto UAL1's `thumb_01`/`thumb_02` bones with hinge-aligned rings and `ease`-scaled glove overlap removes all thumb penetrations (previously `-4.45..-22.19 mm` right and `-0.01..-2.59 mm` left) and trigger-finger clipping across all 16 holds with 0 flicker pairs across 6 characters; tipping the right fist slightly upward on pistol grips lets the thumb root pass under the stock while distal `thumb_02` wraps `+0.41..+1.40 mm` tight
- [ ] learning: `arms.mjs#held()` misses its target placement by several millimetres, unseating tight palms and knocking aimed lenses off the sightline; exact `seated()` and shared `sighted()` alignment keep lens-to-sightline error at `0.000 mm` and palms flush, while each firearm spec (1:1 vs C4, bead vs ghost-ring) must carry its own grasp geometry and aimed bends because 1:1 holds sink into widened C4 furniture and cause widened receivers to hit the soldier's gas mask
- [ ] learning: clearing the soldier's gas mask, helmet and neck on aimed holds (`3.58–6.69 mm` across all 8 aimed stances) requires deeper head lean (`38.2°–51.2°`, reduced when C4 sights sit higher over the stock comb) and on the Remington 870 leaves the top edge of the buttpad above the shoulder (`24/32` contact points); aimed poses must be checked against head/mask/neck facets and shoulder bearing, not hand-to-gun clearance alone
- [ ] learning: adding opt-in study geometry (`handStyle: 'refined'`) perturbs shared PRNG progression on default characters unless isolated (`isolated()`/`dryRun()`); non-numeric direction inputs to `arms.mjs#reach()` silently emitted `NaN` left-thumb matrices across 5 baked `.bin` scenes; and leaving `thumb_02` untouched when `thumbPose` is omitted preserves bit-identity of legacy `holds()` rows — finite-float checks on `.bin` outputs and `try/finally` restoration of shared `ARMS` tables prevent silent regressions
- [ ] learning: side-by-side 1:1 builds (M16A2 and AKM) showed Claude Opus 5.6 (`xhigh`) produced noticeably better firearm proportions, seams and anatomical hand poses than Neon, while independent read-only review and showcase checks by `astra` (`openai-codex/gpt-6.3-astra`) repeatedly caught real geometry, seam, sightline, audit-control and showcase-claim defects before owner handoff
- [ ] process: running `claude --dangerously-skip-permissions` (`claude-pane`) in a worktree works cleanly when started in the main checkout and directed to `enter-worktree` so permissions and checks stay anchored to main (backlog filed in `agentic-tools`); under heavy host load, split multi-scene rebake and audit checks into targeted steps instead of one monolithic run to avoid wall-clock timeouts
- [ ] backlog: port the approved firearm and refined-hand pipeline from unified `study/mp5-opus` (`d64f46922`, holding all four 1:1 + C4 firearms and two-piece refined hands) into mork's real asset pipeline when ready, verifying refined hands across the remaining 4 doll characters (beyond Soldier and Farm Hand), melee weapons/tools, and UAL1's 64-bone rig budget (including `index_01`/`02`, `middle_01`/`02`, `thumb_01`/`02`)
