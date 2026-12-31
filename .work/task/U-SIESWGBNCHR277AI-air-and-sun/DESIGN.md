# Design: the trial of the game's light

The trial draws the whole light with real values and is not merged. It answers: does it look like the study, does it fit the time, and can one still see enough. PLAN.md has formulas and tests, CARRIED.md what lands later.

*Measured* is GPU p99 on the reference machine. "The study" is task/look-study. Lines are those of 435599294, and those of what the third check (2026-12-30, `gpc21:/opt/coding/share/mork/air-and-sun/design-check-3.md`) corrected are main's at 1abc2a63.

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
- *Without sky:* content's fixed shares for the six directions, mixed for a slanted surface as today (`terrain.c:235`). The underside's .5 is raised to the floor below.
- *Between:* by the sky light that reaches the place, before the hour is laid on it. Up to half of the most there is, it counts as without sky; from there it goes in a straight line to open. A lamp doesn't change this, so a lit room gets no sun.

**The floor.** No channel of shade is under F = 0.75^2.2, which is three quarters of the brightness on the screen. Corner darkening comes on top: the darkest case of both is then .57 of the brightness; today it is .56, on undersides (*worked out*).

**Figures** keep today's rule: a sun of their own that stands still, and a share from below to above (`actors_render.c`, `lit`), at every hour and for every figure. Lit by the shade they come up to the brightness of the wall behind them (STATE.md, step 8). So they are the one thing under the floor, at .46 of the brightness at the darkest, as today. In the wood it costs some of what it gains before walls. The actual model's colours are chosen with this in view. Haze and tone go over them as over all else.

**The night's ceiling.** Upper sky light and moon together are at most 1 on each channel, so no surface looks better lit than a zombie finds it.

## Where it goes in each shader
One GLSL text in `sky.h` holds shade and haze. The processor works out one block of numbers a frame.

| Drawn | Today | With the light |
|---|---|---|
| Blocks, dug and cut faces, coarse faces, far flat faces joined into one, ladders | one of six shares by facing (`terrain.c:1116`) | one of six ready entries: shade in the open, and the share without sky |
| Slopes of slanted blocks, near ones and far ones joined into one | half up, half downhill (`terrain.c:1121`). The bits over the facing hold which voxels light them (`:187`), and on a joined slope where it begins and how long it is (`:292`) | one of four more ready entries, each for the slope's true direction, chosen by the turns in `v_block`. `v_face` stays as it is: a joined slope has only 7 bits free, and `held_on_course` (`:651`) reads all from bit 20 up |
| Natural facets, and slopes inside a voxel | one share, worked out per triangle in the vertex stage and packed over the facing in `v_face` (`terrain.c:237`, `:398`) | the same place holds four numbers of 7 bits: three for the open, one for no sky |
| Figures | a sun of their own, which also shines in caves, per pixel (`actors_render.c:95`) | as today. The trial can put the shade on them too (the word `figures`), to compare |
| Trees and rocks, with cracks and aim line | the same formula again, always open (`plants_render.c:84`) | the same as figures, always open |
| Slates and trim, near and far | one share from the triangle's own normal, packed as for facets (`terrain.c:527`). Tone is apart, in three bits of `v_block` | the facets' way: four numbers of 7 bits in the same place |

- **No varying is added.** One costs about 0.5 ms (L-Q3SNOLQFDSZW5XB5).
- **One function packs.** Facets, slopes inside a voxel, and slates and trim pack in three places (`terrain.c:237`, `:398`, `:527`); one GLSL function serves all, and sets the facing in the low three bits as before.
- **No stage of terrain may lose a group of pixels.** Cracks and ladders stand at 84 registers, the most for three (D-MWGTGN6IT2ARCEVZ). So shade is unpacked after the lights are gathered, and haze is worked out after that.
- **Figures are drawn depth first, then lit,** by programs that share `ACTOR_VS` and must place a corner exactly alike. Shade is worked out in the lit program only, behind a define; `gl_Position` keeps its `invariant` and its lines.
- **`lit_surface` takes a `vec3`** for facing in both its forms (`light_check.h:76`, `:91`), with the product grouped as it is: regrouping it once cost 0.13 ms.
- **Packing keeps floor and ceiling.** The 7 bits stand for F + (1 − F) · n / 56: 0 is F, 56 is exactly 1, and 127 is 1.59, over the brightest shade there is (1.545). Rounding to the nearest can't cross F or 1, and is off by at most .003 on the screen (*worked out*). The ready entries are rounded the same way, so a block and a facet that look the same way are equal. Figures and trees aren't rounded and may differ by that .003.
- **On figures and trees** a value mixed between corners that keep the floor keeps it too. Trees have flat normals (`tools/plants/modelling.mjs:2`), so shade per corner looks the same there.
- **Cracks, finish and wounds** change only the own colour. The mark on the aimed block is blended over the terrain (`window_main.c:902`) and gets only the tone curve.

## Never darker than the sim
**What the light check judges stays as it is:** step 4 alone. `light_check.h:86` writes out the light a pixel was drawn with, before `fade`, and shade is multiplied to the colour, not to that. Both builds' lights are compared pixel by pixel, since equal counts can hide a new fault, and which pixels fail is compared by itself.

**What the check doesn't see:**
- *Shade* gets a signal of its own in the trial: a check run counts pixels under the floor, coarse faces too. A second test works the shade out again from the direction, at the corners for figures and trees, since half a sun would pass the first.
- *Haze* is distance and outside the rule (D-UHPLHWSKSBGO7K5L).
- *Tone* changes nothing up to moonlit white. Above it, it takes up to 4.9 % of the brightness, and up to a fifth of one channel of a strong colour. No decision allows that yet (question 6).

**Trees have a mark of their own** (P7) since step 2 (`plants_render.c:87`). A crown where no land is held is judged by the open sky, carried light and beam at its point (PLAN.md, step 2).

## Where things meet the ground
The dark strip beside walls is mended: natural ground takes a soft light that is never under the sim's (D-SCEBTDIM2QP6WKIN), and the light check stands in a yard (`yard-light`).

**Shade where things meet the ground** (B-OWPXBYD46VLIJD76, first step) isn't in the trial. Natural ground has no corner darkening (`terrain.c:222`), and its corners lie up to 2 m apart. So this is a later step (PLAN.md, part C). The owner named these shadows, so the look waits for it.

## Sun, moon and sky
**Heights,** straight lines between: −10° at 5:00, 15° at 7:00, 50° at 12:30, 15° at 18:00, −10° at 20:30, −50° at midnight. The bearing is the study's 162° at 12:30 (x its cosine, z its sine) and moves 15° an hour. The moon stands opposite. Each grows from nothing at the horizon to its whole at 5° up, so there is one at a time and no jump. The sun sets at 19:30.

Looks go in straight lines too: high sun from 35° up, low sun at 10°, night from −5° down. The sky's own colours, its glow and its clouds go over more slowly: the day's from 10° up, the night's from −10°, at 20:30 and 5:00. Content's light lasts on the ground until then, and a sky that went with the shade stood dark over lit ground at eight.

**The sky** is one triangle drawn after the terrain, so only pixels that show sky pay. Today it is the clear colour (`window_main.c:887`). A low colour goes smoothly into an upper one from the horizon to seven tenths of the way up. A glow is added toward the sun by the square of the turn, and fades with height. Clouds have two of the study's three layers and stand still. Stars come out between −5° and −10°, a cloud dims the ones behind it, and by day they cost nothing. Neither sun nor moon has a disc: the owner's page says so. The gradient shows faint bands, one step of 255 apart. Half a step of noise in the sky's own draw, before the colour is rounded, nearly takes them away; in the window's draw it comes too late and puts grain on flat walls.

**Haze** takes the horizon's colour in the direction of the look, as bright as the place's own sky light, before the hour. A place no light reaches is black, and a lit place without sky light fades to black. Elsewhere the haze becomes, over the fog's last stretch, the colour of the sky right behind it, gradient and glow included, but without clouds.

**A flaw to show the owner:** a hill at the view's edge that reaches higher than the clouds' lower limit shows as a cloudless patch. The study had it too; to mend it, three shaders would have to draw clouds. Below that limit there must be no edge.

**Another, from before the light:** the haze goes by distance only, while the view also ends downwards, 48 m under the eye at the measured view and 96 m at the shipped one. Ground cut there, some 110 m off, is not yet hidden, and the sky shows through as a pale patch, blue without the light. At the shipped view the height at noon has none, so it stays: hiding it by depth would also hide what stands near in a valley. The owner's pictures are taken at the shipped view.

What is left of a surface is the fog's share times exp(−((d − from) / thickness)^power), nothing taken before `from`. The fog begins at three quarters of the view, not at five eighths.

| Metres | 12 | 24 | 48 | 80 | 96 | 112 |
|---|---|---|---|---|---|---|
| Today | 1 | 1 | 1 | 1 | .67 | .33 |
| Study, warm | .98 | .91 | .76 | .58 | .33 | .14 |
| Proposed, warm | .99 | .96 | .89 | .79 | .75 | .35 |
| Proposed, cold | .97 | .91 | .80 | .65 | .59 | .26 |

**The tone curve** is arithmetic in the draw that scales the world to the window (`world_target.c:17`), so it needs no pass of its own and leaves the HUD alone. Contrast, saturation and tint all fade in together: none of them up to moonlit white, whole .18 above. That is .267 as shipped, and never less. The formula is in PLAN.md, step 7. The viewpoint's shot and the shot from the eyes show the world before that draw (`window_main.c:937`, `:1136`), so for them the trial draws it once more into a picture of its own, without the HUD. `--shot` and the UI's shots read the window (`:1364`, `:1089`) and have the tone already: they must not get it twice.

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
| Clouds at night, light and dark alike | 151a22 | 161c23 |
| Upper sky light and moon, night | .65 and .35 | .75 and .25 |
| Air: from, thickness, power | 6 m, 240 m, 1.25 | 4 m, 160 m, 1.15 |
| Saturation, tint | .80, fffaf2 | .72, f4faff |

Halfway's air is 5 m, 200 m, 1.2. For all: lower sky light at night F, contrast .40, tint × 1.02, the light's hue as today, the night's low sky today's 0a0d12 and its upper one the study's 090c14.

**Either palette works.** Shade's bounds don't depend on the colour. Warm, at 12:00, before haze and tone, a neutral surface comes out on the screen at 1.08 of its own brightness when it is flat ground, 1.02 as a wall facing −x, .80 as one facing away (*worked out*; red, green and blue weighted .2126, .7152, .0722). Walls today are at .82 or .90. So today's colours may come out too pale. Until the owner has chosen, the trial shows two palettes.

## Cost against room
| p99, ms | Terrain, of 7 | Free | Frame, of 14 | Free |
|---|---|---|---|---|
| Street by day | 3.82 | 3.18 | 5.42 | 8.58 |
| Street at night, flashlight | 4.77 | 2.23 | 6.34 | 7.66 |
| Street, walking | 4.29 | 2.71 | 6.02 | 7.98 |
| The same, slate house everywhere, by day | 4.28 | 2.72 | 5.85 | 8.15 |
| The same at night, flashlight | 5.30 | 1.70 | 6.84 | 7.16 |
| The same, walking | 4.80 | 2.20 | 6.46 | 7.54 |
| Porch, flashlight | 5.76 | 1.24 | | |
| **Under the overhang, flashlight, with a body** | 6.91 | **.09** | | |
| **A friend's flashlight from behind, close to the wall** | 7.02 | **over** | | |
| **Under the overhang, no body** | 8.00 | **over** | | |
| **Porch, two flashlights** | 7.58 | **over** | | |

*Measured:* streets at 587dc56a8, with slates, trim and far houses. The review's fixes after it add 28 triangles a house. Views close to the house at 3cd2bdc4c (D-MWGTGN6IT2ARCEVZ), before the far houses. The pin's own still views, trees included (STATE.md, Evidence): the wood takes 2.81 by day and 4.44 by flashlight, and the tightest is the lane between two walls by flashlight, 5.95.

**The window has 2.5 ms** in a window of 1920×1080 (the owner, 2026-12-29; it was 1). It takes 2.14 there in the street, so tone has about 0.36.

| Part | Counts to | *Guess*, ms |
|---|---|---|
| Shade | terrain | 0.1 to 0.2 |
| Haze | terrain | 0.1 to 0.2 |
| Sky | terrain | 0.3 in a street, 0.8 when mostly sky |
| Tone | the window's pass, of 2.5 | at most 0.03 (*measured* for a trial curve, at 1080 lines too), saturation and tint not in it |
| Shade on figures and trees | their own | about 0: from pixels to corners |
| Haze on trees; on figures | their own | 0.1 to 0.2 in the wood; 0.2 to 0.4 in a horde at arm's length |

**The mark: at most 0.7 ms more for terrain and sky together, in every view.** Three views close to a dressed house are over 7 ms without the light, and one is .09 under it. They are held to the mark, not to 7, and the owner sees both figures. The lit horde at arm's length takes 3.09 of its 4 ms with the new zombie (2026-12-30), and the actual model wants some of the 0.9 that is left. So the light adds as little to figures as it can, and haze on them is worked out by the figure and not by the pixel.

**Dropped first,** if the mark or a limit is missed: the clouds' second layer; the glow in the haze, short of that last stretch; for the window's part, saturation and tint. Anything more goes only on the owner's word.

## The backdrop of hills (B-3VLDGTE35C5JTYEF)
**After the trial, not in it.** The study's farmyard gets its depth from it. Ground fades wholly into the sky's colour at 128 m, so hills behind it would stand on a pale band. How they meet depends on the haze the owner picks.

## The trial
**What is compared.** Two builds from one pinned commit: without the light and with it. The pin lies before task/base-on-facets' change of the base ground, since figures can't be compared across it. What lands is built anew after it. The pin is PLAN.md's part A, with the finished house and the colours if they are in by then. If it moves, everything is taken anew. All else is the same in both.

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
7. **How are zombies lit?** *Recommended:* as today, darker than what is around them. Lit like the world they look more part of it, and are harder to see before a wall. Both are shown, also where the recommended one is worse.
