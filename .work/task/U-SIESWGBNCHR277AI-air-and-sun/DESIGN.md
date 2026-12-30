# Design: the trial of the game's light

The trial draws the whole light with real values and is not merged. It answers: does it look like the study, does it fit the time, and can one still see enough. PLAN.md has formulas and tests, CARRIED.md what lands later.

*Measured* is GPU p99 on the reference machine. "The study" is task/look-study. Lines are those of 435599294.

## The rule
Everything drawn in the world gets its colour in this order:

1. **Its own colour**, with finish, dirt, cracks and wounds already on it.
2. **times corner darkening**, where it has any, as today.
3. **times shade**, a share for each of red, green and blue. New, in place of today's single share.
4. **times the light at the place**: the sim's level through the night's curve, then the light's hue. Not touched.
5. **then haze**, by distance.
6. **then the tone curve**, once, for the finished picture.

**Shade** depends on two things only: where the surface looks, and how open the place is to the sky.
- *In the open:* a mix of a lower and an upper sky light, by how far the surface looks up, plus the sun's or moon's light times how squarely it looks at it.
- *Without sky:* content's fixed shares for the six directions, mixed for a slanted surface as today (`terrain.c:222`). The underside's .5 is raised to the floor below.
- *Between:* by the sky light that reaches the place, before the hour is laid on it. Up to half of the most there is, it counts as without sky; from there it goes in a straight line to open. A lamp doesn't change this, so a lit room gets no sun.

**The floor.** No channel of shade is under F = 0.75^2.2, which is three quarters of the brightness on the screen. Corner darkening comes on top: the darkest case of both is then .57 of the brightness; today it is .56, on undersides (*worked out*).

**The night's ceiling.** Upper sky light and moon together are at most 1 on each channel, so no surface looks better lit than a zombie finds it.

## Where it goes in each shader
One GLSL text in `sky.h` holds shade and haze. The processor works out one block of numbers a frame.

| Drawn | Today | With the light |
|---|---|---|
| Blocks, dug and cut faces, coarse faces | one of six shares by facing (`terrain.c:730`) | one of six ready entries: shade in the open, and the share without sky |
| Slopes of slanted blocks | half up, half downhill (`:735`). Their spare bits hold which voxels light them (`:175`, `:218`) | one of four more ready entries, each for the slope's true direction. The bits stay as they are |
| Natural facets, and slopes inside a voxel | one share, worked out per triangle in the vertex stage and packed over the facing in `v_face` (`:224`, `:335`) | the same place holds four numbers of 7 bits: three for the open, one for no sky |
| Figures | a sun of their own, which also shines in caves, per pixel (`actors_render.c:93`) | the whole shade per corner. `v_shade` takes the place of `v_normal` |
| Trees and rocks, with cracks and aim line | the same formula again, always open (`plants_render.c:70`) | the same as figures, always open |
| Slates and trim (not built yet) | task/roof-shape plans four bits of shade | the shade of their own triangle, by the facets' way. Those four bits are for tone only |

- **No varying is added.** One costs about 0.5 ms (L-Q3SNOLQFDSZW5XB5).
- **Packing keeps floor and ceiling.** The 7 bits stand for F + (1 − F) · n / 56: 0 is F, 56 is exactly 1, and 127 is 1.59, over the brightest shade there is (1.545). Rounding to the nearest can't cross F or 1, and is off by at most .003 on the screen (*worked out*). The ready entries are rounded the same way, so a block and a facet that look the same way are equal. Figures and trees aren't rounded and may differ by that .003.
- **On figures and trees** a value mixed between corners that keep the floor keeps it too. Trees have flat normals (`tools/plants/modelling.mjs:2`), so shade per corner looks the same there.
- **Cracks, finish and wounds** change only the own colour. The mark on the aimed block is blended over the terrain (`window_main.c:880`) and gets only the tone curve.

## Never darker than the sim
**What the light check judges stays as it is:** step 4 alone. `light_check.h:78` writes out the light a pixel was drawn with, before `fade`, and shade is multiplied to the colour, not to that. Both builds' lights are compared pixel by pixel, since equal counts can hide a new fault, and which pixels fail is compared by itself.

**What the check doesn't see:**
- *Shade* gets a signal of its own in the trial: a check run counts pixels under the floor, coarse faces too. A second test works the shade out again from the direction, at the corners for figures and trees, since half a sun would pass the first.
- *Haze* is distance and outside the rule (D-UHPLHWSKSBGO7K5L).
- *Tone* changes nothing up to moonlit white. Above it, it takes up to 4.9 % of the brightness, and up to a fifth of one channel of a strong colour. No decision allows that yet (question 6).

**Trees get a mark of their own** (P7). They say "figure" today (`plants_render.c:73`) and write no row or bone (`:292`), so they are judged by whichever figure was drawn there before (`check.rs:629`), and a broken flashlight on trees slips through. The mark goes into both builds first. A crown where no land is held is judged by the open sky, carried light and beam at its point (PLAN.md, step 2).

## The dark strip beside walls (B-X5YOHU53PHIWSSTY)
**Not mended here, but before houses and light go to main.** A natural facet is up to four voxels wide and has light at its corners only (`facets.rs:312`). Between them it is drawn up to 0.75 of a level too dark. The fault is in the light at a place, which this unit doesn't touch.
- The light makes the strip a little plainer: at noon, flat neutral ground loses .7 % more of the screen's brightness, on top of 5 % (*worked out*).
- The check fails in any yard until it is mended. In the trial the same pixels must fail in both builds.
- *Recommended:* a unit of its own that splits only the facets concerned.

**Shade where things meet the ground** (B-OWPXBYD46VLIJD76, first step) isn't in the trial. Natural ground has no corner darkening (`terrain.c:210`), and its corners lie up to 2 m apart. Mending the strip adds none beside a tree or an evenly lit wall, so this is a later step (PLAN.md, part C). The owner named these shadows, so the look waits for it.

## Sun, moon and sky
**Heights,** straight lines between: −10° at 5:00, 15° at 7:00, 50° at 12:30, 15° at 18:00, −10° at 20:30, −50° at midnight. The bearing is the study's 162° at 12:30 (x its cosine, z its sine) and moves 15° an hour. The moon stands opposite. Each grows from nothing at the horizon to its whole at 5° up, so there is one at a time and no jump. The sun sets at 19:30.

Looks go in straight lines too: high sun from 35° up, low sun at 10°, night from −5° down.

**The sky** is one triangle drawn after the terrain, so only pixels that show sky pay. Today it is the clear colour (`window_main.c:869`). A low colour goes smoothly into an upper one from the horizon to seven tenths of the way up. A glow is added toward the sun by the square of the turn, and fades with height. Clouds have two of the study's three layers, stars cost nothing by day.

**Haze** takes the horizon's colour in the direction of the look, as bright as the place's own sky light, before the hour. A place no light reaches is black, and a lit place without sky light fades to black. Elsewhere the haze becomes, over the fog's last stretch, the colour of the sky right behind it, gradient and glow included, but without clouds.

**A flaw to show the owner:** a hill at the view's edge that reaches higher than the clouds' lower limit shows as a cloudless patch. The study had it too; to mend it, three shaders would have to draw clouds. Below that limit there must be no edge.

What is left of a surface is the fog's share times exp(−((d − from) / thickness)^power), nothing taken before `from`. The fog begins at three quarters of the view, not at five eighths.

| Metres | 12 | 24 | 48 | 80 | 96 | 112 |
|---|---|---|---|---|---|---|
| Today | 1 | 1 | 1 | 1 | .67 | .33 |
| Study, warm | .98 | .91 | .76 | .58 | .33 | .14 |
| Proposed, warm | .99 | .96 | .89 | .79 | .75 | .35 |
| Proposed, cold | .97 | .91 | .80 | .65 | .59 | .26 |

**The tone curve** is arithmetic in the draw that scales the world to the window (`world_target.c:17`), so it needs no pass of its own and leaves the HUD alone. Contrast, saturation and tint all fade in together: none of them up to moonlit white, whole .18 above. That is .267 as shipped, and never less. The formula is in PLAN.md, step 7. Shots show the world before that draw (`window_main.c:913`, `:1100`), so for them the trial draws it once more into a picture of its own, without the HUD.

## Values
Linear light, red, green, blue. F is never written rounded. The study's sky lights are scaled up until the lowest channel is F. Halfway is the mean, but for the air.

| | Warm | Cold |
|---|---|---|
| Upper sky light, day | F, .684, .951 | .763, .812, .870 |
| Lower sky light, day | F, .539, .574 | F, .583, .656 |
| Sun, high | .950, .652, .402 | .590, .646, .697 |
| Sun, low | .950, .500, .220 | .590, .580, .560 |
| Sky by day: low, upper, glow | b2aa9a, 6d8598, e8c896 | 9fa7ad, 858f98, c4cacd |
| Glow, high and low sun | .75, .90 | .35, .50 |
| Clouds: light, dark, amount, lower limit | e6d2ae, 8b9092, .60, .12 | b4bbc0, 79838c, .80, .10 |
| Upper sky light and moon, night | .65 and .35 | .75 and .25 |
| Air: from, thickness, power | 6 m, 240 m, 1.25 | 4 m, 160 m, 1.15 |
| Saturation, tint | .80, fffaf2 | .72, f4faff |

Halfway's air is 5 m, 200 m, 1.2. For all: lower sky light at night F, contrast .40, tint × 1.02, the light's hue as today, the night's low sky today's 0a0d12 and its upper one the study's 090c14.

**Either palette works.** Shade's bounds don't depend on the colour. Warm, at 12:00, before haze and tone, a neutral surface comes out on the screen at 1.08 of its own brightness when it is flat ground, 1.02 as a wall facing −x, .80 as one facing away (*worked out*; red, green and blue weighted .2126, .7152, .0722). Walls today are at .82 or .90. So today's colours may come out too pale. Until the owner has chosen, the trial shows two palettes.

## Cost against room
| p99, ms | Terrain, of 7 | Free | Frame, of 14 | Free |
|---|---|---|---|---|
| Street by day | 3.65 | 3.35 | 5.23 | 8.77 |
| **Street at night, flashlight** | 5.63 | **1.37** | 7.23 | 6.77 |
| Street, walking | 4.16 | 2.84 | 5.82 | 8.18 |
| Wood by day, with trees | 3.6 | 3.4 | 5.0 | 9.0 |
| **Wood at night, flashlight, with trees** | 6.4 | **.6** | 7.8 | 6.2 |

*Measured:* streets at 06b585c8e by task/roof-shape, one run each. Wood at 3514cd60d, one span for both, by night the worst of five. Three warnings:
- **The window has 2.5 ms** in a window of 1920×1080 (the owner, 2026-12-29; it was 1). It takes 2.14 there in the street, so tone has about 0.36.
- **Streets differ.** The town's earlier place took 6.46 and 6.56 at night.
- Slates, trim and far slopes are in neither.

| Part | Counts to | *Guess*, ms |
|---|---|---|
| Shade | terrain | 0.1 to 0.2 |
| Haze | terrain | 0.1 to 0.2 |
| Sky | terrain | 0.3 in a street, 0.8 when mostly sky |
| Tone | the window's pass, of 2.5 | 0.2 to 0.4 in a window of 1080 lines |
| Shade on figures and trees | their own | about 0: from pixels to corners |
| Haze on trees; on figures | their own | 0.1 to 0.2 in the wood; 0.2 to 0.4 in a horde at arm's length |

**The mark: at most 0.7 ms more for terrain and sky together, in every view.** It is an aim: the town's earlier place would go over 7. The lit horde at arm's length takes 3.09 of its 4 ms with the new zombie (2026-12-30), and the actual model wants some of the 0.9 that is left. So the light adds as little to figures as it can, and haze on them is worked out by the figure and not by the pixel.

**Dropped first,** if the mark or a limit is missed: the clouds' second layer; the glow in the haze, short of that last stretch; for the window's part, saturation and tint. Anything more goes only on the owner's word.

## The backdrop of hills (B-3VLDGTE35C5JTYEF)
**After the trial, not in it.** The study's farmyard gets its depth from it. Ground fades wholly into the sky's colour at 128 m, so hills behind it would stand on a pale band. How they meet depends on the haze the owner picks.

## The trial
**What is compared.** Two builds from one pinned commit: without the light and with it. The pin is PLAN.md's part A, with the finished house and the colours if they are in by then. If it moves, everything is taken anew. All else is the same in both.

**A switch for each part:** palette, shade, sky, clouds, haze, tone, and the state. Shaders are built without the parts that are off, so each part's time shows. The study's values are a state of their own.

**Views:** the farm, a town street, the wood, crags and a hillside, and a height, each beside the study's picture, at noon, in the evening, and at night without and with a flashlight. The rest is in PLAN.md, step 3.

**Runs** are in PLAN.md, step 8. Each is held to its limits by a gate, the horde to 7 and 14 ms too, at the measured view of 128 × 48 m. The shipped 128 × 96 m is reported beside it.

**Seeing zombies.** The owner plays the same night on both builds, without and with a light, in a wood and against a wall, in all three states. Zombies stand at 4.8, 12, 24, 48 and 96 m, and the owner says for each distance whether they saw them in time. The zombies' contrast is measured beside it (PLAN.md, step 8), the worst first. It points to what to look at; the verdict is the owner's.

**A last comparison** settles the look: the chosen colours, the dressed house and the contact shade, seeing and time measured again, and what still differs from the study.

## For the owner
Asked with the pictures side by side and a build they can play.
1. **How much haze?** The study's gives more depth and hides a horde at 96 m. *Recommended for now:* the thinner one. Shown with it: the played result at 96 m, the cloudless patch, the missing backdrop.
2. **How deep may shade be?** *Recommended:* the way a surface faces takes at most a quarter of the screen's brightness, also in caves. Dark corners come on top.
3. **The study's darkened picture corners?** *Recommended:* no. They hide things by where they are on the screen.
4. **Do trees count to terrain's 7 ms?** The budget doesn't say. *Recommended for now:* yes, by the span that holds both.
5. **Does the shipped view get a limit of its own?** The budget holds at the measured view only. *Recommended:* yes, 14 ms for its whole frame, and none for terrain alone.
6. **May the tone curve darken bright places a little?** By up to 4.9 %, and one channel of a strong colour by up to a fifth. The light check doesn't see it. *Recommended:* yes: it gives the study its contrast, and nothing up to moonlit white changes. Without the loss, middle tones are flatter and colours paler. Both are shown.
