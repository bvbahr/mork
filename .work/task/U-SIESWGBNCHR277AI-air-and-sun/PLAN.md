# Plan: task/air-and-sun

The trial is designed in DESIGN.md. What is thought out for landing is in CARRIED.md. Each step is a commit or a few, and the next one starts when its proof is there.

## A. The build without the light
These three change no picture. They may go into task/building-plans by themselves. Their last commit is the pin: `a45b00543`.

1. **Timers.** Two new spans, each around what it holds, since p99s can't be added. Spans may nest (`client/src/gpu.c:8`).
   - *The land:* trees and rocks, terrain, and later the sky, so that either answer to the owner's question about trees can be judged.
   - *The window:* the UI's upload (`ui_window_flush`), the draw of the world into the window, and the UI. It is held to 2.5 ms (1 when this was built).
   - Terrain's own span takes the sky in when there is one; the sky's inner span comes with it (step 5).
   - *Gates:* the street's three runs, the wood by day and night with nothing struck and with 64 trees struck, the wall of cracks and the horde are held to 14 ms a frame, 7 ms of terrain and 2.5 ms of window. The horde's figures are reported with the upload against 4 ms, and trees with terrain against 7. Neither fails a run: the first is over today, the second waits for the owner.
   - *Files:* `client/src/gpu.h`, `window_main.c`, `capi/src/timings.rs`, and the harness (`timing.rs`, `frames.rs`, `frame_gates.rs`, `frame_run.rs`).
   - *Proof:* a run whose log lacks a span, or is over one limit of the three, fails; one test for each. On the reference machine: five visits of the build before for the spread, then the new build's old spans lie within it.
2. **The trees' mark in the light check.** A surface of its own, judged at its own point, with the flashlight walked to that point as the shader does it.
   - *What is held is judged as ever.* The client keeps some chunks behind that lie outside its view distance. A tree in one of them is judged by the light worked out there, a lamp's too.
   - *A crown where nothing is held is judged, not excused.* Trees are drawn for each column up to one chunk past the view distance, at whatever height their ground is, and a crown reaches up to 3 m over that. Where the chunk isn't held, three things are still known: the open sky of the hour, the carried lights and the beams. The pixel must be drawn at least as bright as the brightest of them. The open sky is the most the sim could give by the sky, so this asks more than the sim, never less. Only the light of a standing lamp there would be missed.
   - *Where that holds:* only for a tree's or rock's pixel, only where the chunk's light can't be worked out, and only if the chunk lies outside the view distance about the centre the client follows (`Within::holds`). Such pixels are counted by themselves. A tree's pixel in a chunk that should be held and isn't is `outside` and fails.
   - *A chunk the server refused as far from the player* is no missing chunk, even within the view: a client that looks from its player's eyes can be a step ahead of the server, and goes without it until its next look or placement. A tree there is judged like one past the view and counted apart (`plants-refused`). Refused for another reason, or not answered yet, it is `outside`.
   - *How far out a pixel is believed at all:* two chunks past the view distance on the ground, counted from the eye's chunk and not from the followed centre, since the columns to draw are counted from the eye (`plants_scene.c:253`). One is the column's, one the crown's. The two centres can be a chunk apart while a border is crossed. Any other surface stays at one chunk, as today. Beyond that the picture is refused.
   - *Proof, tests in the core:* the crown 187 m off passes, and fails when it is drawn darker than the open sky or than a beam on it; a tree near by with a broken flashlight fails; a lamp in a chunk kept outside the view distance is asked of a tree there; with the eye a chunk past the followed centre the farthest crown still counts, and one a chunk farther is refused; a tree in a missing chunk inside the view fails; terrain past the view stays a bad sample; a tree's pixel is judged the same whatever figure was drawn behind it.
   - *Proof, runs:* `wood-light` by day and `wood-light-beam` with a flashlight at night pass, and must show trees judged, and trees in the beam. `darkened-plants`, with the trees' light halved, and `darkened-plants-beam`, with the flashlight left off the trees alone, fail the check. Both look up into the trees: the check leaves about half of the natural ground unjudged, as its points lie in shut voxels, and fails a frame when over a tenth of it is left out. Since D-SCEBTDIM2QP6WKIN the check also judges a yard (`yard-light`).
3. **Views,** each at noon, in the evening (18:45, sun at 7.5°), and at night without and with a flashlight.

   | View | Set | Beside it |
   |---|---|---|
   | Farm with the loft house | to write, from `trial-slate-house` | `look-things/rural-warm.png`, `rural-night.png` |
   | Town street, and two more places of the town | `trial-town-street`, two to write | |
   | Wood | `trial-new-ground-wood` | `woods-and-rocks/hills-wood-warm-day.png` |
   | Crags and a hillside | to write | `crags-warm-day.png`, `look-facets/day-slope-warm.png` |
   | A height, far slopes and mostly sky | to write | |

   Also: a walk towards a village with a broken roof; a cave, a tunnel and a closed room, which must stay dark; the same room with a torch in it, and the cave's mouth with a bright carried light; and one view with cracks, wounds and the aim mark, which must still stand out.
   - *Proof:* pictures, the light check's pixels and five timed visits of each, kept with the pin's id.

## B. The light, never merged
Branch `trial/light` from the pin, each part on its switch. The switch for haze puts the fog's beginning back to five eighths too; three places state it (`content/measured/reference-machine.ts:11`, `content/sets/trial.ts:234`, `content/local/view_distance.ts:20`), a set that tests the choices is a fourth and may stay (`content/sets/view-choices.content.ts:20`), and `tools/content/tests/measured.rs:52` and `:64` expect the measured value. Before the owner plays, both builds start without a saved choice of view, which would beat the default.

**After each step, two comparisons with the pin:**
- *All switches off:* the pictures are the same, pixel for pixel.
- *Switches on:* the light check writes out what it read for each pixel (light, point, surface), and a script lays both builds' side by side. Surface and point are the same. The light differs by at most .002 of a level, a tenth of what the check itself lets pass. So a failure of the pin's own must come back at the same pixels by the same amount. Whether the check fails a pixel is compared by itself, and must be the same for each: two values within .002 can lie on both sides of its limit. Scenes stand still, and a pixel whose surface differs is a fault. *It must fail* with the light at one place lowered by .01 of a level.
- Runs that don't check draw another product (`light_check.h:91`). For one view by day and one by night, with and without a flashlight, the ordinary picture and the checked one are within 2 of 255.

4. **Sun, moon and shade,** in all of DESIGN.md's shaders at once.
   - *Shade in the open,* for a normal n of length 1, on each channel: m = (1 + n.y) / 2; shade = lower · (1 − m) + upper · m + strength · light · max(n · d, 0), with d towards the sun or the moon. Strength goes from 0 at the horizon to 1 at 5°.
   - *Without sky:* the sum over x, y, z of n² times content's share for the side it looks to, then raised to F. *Between:* with a the raw sky level over the highest, o = clamp(2a − 1, 0, 1), shade = without sky · (1 − o) + open · o.
   - *Packing,* for the facets and the ready entries by the same rule: n = round(56 · (s − F) / (1 − F)), kept within 0 to 127, read back as F + (1 − F) · n / 56. The test asks for 0 → F, 56 → exactly 1, no value over 1 from one that isn't, and room over the brightest shade of every minute and state (1.545). A state that a mod brings is refused when it goes over 1.59.
   - *Agreement:* packed and ready values are equal; a figure's or a tree's, not rounded, is within .003 of them on the screen, which is half a step at the floor.
   - Normals are made length 1 after a figure's or tree's turn, before shade. A triangle without area keeps today's fallback.
   - *Proof, test:* floor and ceiling over every minute, state and direction, on entries and packed numbers; the six sides, the four slants by their true direction ((up − uphill) / √2) and leaning facets, each as block, facet and figure.
   - *Proof, signal:* in a check run a pixel carries whether any channel of its shade is under F, before edges and covered pixels are left out, on coarse faces too. It must fail a run whose shade is lowered on purpose where the light passes. The signal is a high bit on the mark in `check_part.z` (1024, over every mark there is): `light_check_judge` counts it and takes it off before the core sees the mark.
   - *Proof, value:* one picture of shade alone and one of direction and raw sky level, from the same frame, in a mode of its own that writes them in place of the check's light and part. A script with the formula in its own words works the shade out from the second and lays it over the first, .003 + 1/255 allowed. A figure's or a tree's shade is worked out at a triangle's corners and mixed between them, and the shade of a mixed direction is another. So for this pair of pictures their shader passes both on unmixed (`flat`): each pixel then holds one corner's direction and that corner's shade. It must fail with half the sun, and with the sun on in a closed room.
   - *Copies in the core's tests* (`core/src/world/mesh/tests.rs`, `INTERIOR_BLOCKS_GLSL` and the list of pinned blocks) change in the same commit as the shader. The new copy is held to the rule for packing and for the four slopes, not just to the text.
   - *Proof, registers:* the driver's count for each of terrain's five stages before and after, with a carried light and a flashlight, by the method of L-2FLNQGNOOXHDRXEO. None takes more than its number of groups allows today. One view of plain blocks is timed too, since arithmetic in the vertex stage is paid for every quad (L-2G656AQKKVCIR4PQ).
   - *Proof, places:* cave, tunnel, closed room with and without a torch, and the cave's mouth with a carried light: the raw sky level alone decides how much sun there is. A chunk with cracks shows no border to the next. The street at night timed.
5. **Sky,** with its span inside terrain's. What it costs is judged by the whole frame: with the sky on, part of the window's span moves into terrain's. *Proof:* pictures over a day show no line and no jump; timed on the height; the check's pixels are untouched by it: in a check run the sky writes to the picture only, not to the check's two targets.
6. **Haze.**
   - T(d) = (1 − fogged) · exp(−(max(d − from, 0) / thickness)^power), with fogged from 0 at the fog's beginning to 1 at the view's end. Colour out = drawn · T + haze · (1 − T).
   - last = (how far into the fog's last stretch) · min(raw sky level, 1), as `skyward` is today (`sky.h`).
   - far = the horizon's colour in the direction of the look, with its glow · (1 − last) + the sky's colour in the direction of the look · last. That colour is the sky's own function, gradient and glow included, without clouds and stars. It is worked out only where last is over 0.
   - haze = far · mix(b, 1, last), where b is the encoded brightness of the *raw* sky level. So at the view's end a place under the sky has the colour of the sky behind it, and a lit place without sky light stays dark to the very end.
   - A place of level 0 returns black before any of this, as today. Content may set a sky of level 0, so a raw sky level over 0 doesn't show that there is light.
   - *Proof:* shares read from a picture of surfaces of known colour at the table's distances, within 2 of 255; a lit tunnel without sky light doesn't turn pale at any distance, the last metre included, and a closed dark room is black; far ground meets the sky without an edge *below the clouds' lower limit* (.12 warm, .10 cold, as the height of the look). That is asked at the horizon, at half of the gradient's height, and towards and away from a low sun. Above it the patch is shown to the owner as it is, by day and in every state. Street, wood and horde timed, and the registers counted as in step 4.
7. **Tone,** and a dither against the sky's bands if it can be had within the window's limit. On the encoded colour c, after the picture is scaled to the window:
   - l = .2126 r + .7152 g + .0722 b
   - w = smoothstep(t, t + .18, l), with t = the larger of .267 and (4 / highest level)^(light curve's exponent / 2.2). The second is moonlit white under the exponent in use: .267 at the shipped 2.2, .406 at 1.5. A steeper curve puts it lower, .165 at 3, and there t stays at .267, else a grey at .32 would lose 9.6 %. Content may set any exponent over 0 (`core/src/content/view.rs:188`).
   - k = 1 + contrast · (l · (3 − 2l) − 1), the S-curve l²(3 − 2l) as a factor
   - s = (l + (c − l) · saturation) · k · tint · 1.02
   - out = clamp(c + (s − c) · w, 0, 1)
   - *What follows (worked out):* up to t nothing changes, on any colour. Above, l loses at most 4.9 % of itself, at .39 in the cold state; the brightest grey still rises with every step. A single channel can lose more, up to a fifth on a strong colour, which is what taking colour out means. The bound is on l and relative, and holds for any exponent, as t is never under .267. The light check doesn't see this loss and no decision allows it: it is a question to the owner.
   - *Proof, test:* greys and a grid of colours, black and white, exponents 1, 1.5, 2.2, 3 and 5, all three states: unchanged up to t, l never under .95 of what it was, greys in order, nothing over 1. It must fail when saturation or tint is put on without w, and when t follows a steeper exponent down.
   - *For the owner:* the same curve with out = max(out, c) on each channel, so that nothing gets darker. Bright, strongly coloured places are shown without the curve, with it, and with that: a red roof, grass and a painted wall in the sun, at noon and in the evening. *What it looks like:* the middle tones keep their light, so contrast comes only from the brighter ones, and colours turn paler instead of deeper.
   - *Proof, pictures:* shots are taken by the same shader into a picture of the world's size, without the HUD. At a window of that size they equal the window's pixels. The HUD's pixels are unchanged. The window's span at 1080 lines is within 2.5 ms with the UI. Without tone it takes 2.14 there.
8. **All together.**
   - *Held to 7 and 14 ms, and 2.5 ms for the window:* the street by day, walked, and at night with a flashlight; two more places of the town at night; the wood by day and night; the height; the porch, the overhang and a friend's light from behind, before the dressed house (D-MWGTGN6IT2ARCEVZ), held to 0.7 ms more and not to 7; `frame-cracks-wall`; the horde, `new-ground-d256-night-lit`. Its gate already asks that the horde has arrived. The horde's figures with the upload are held to the pin's and reported against 4 ms. The processor's time for the frame's numbers and the upload are read too.
   - *First* each build is started once, since the driver then compiles its shaders (B-ZHI5U2NBNGWSKYWR). That start is reported by itself.
   - *How:* five visits of the pin alone give each run's spread. Then five pairs, the builds in turn. A limit is kept if every visit is within it. A part's cost is the pairs' median difference, with the worst pair beside it. A difference smaller than the spread proves neither cost nor none: ten more pairs, and if it stays so it is "not known", which for the horde's figures goes to the owner. What is over the mark is cut in DESIGN.md's order and timed again.
   - *Zombies:* for each state, distance (4.8, 12, 24, 48, 96 m), palette and hour, in the wood and before a wall, flashlight off and on, at eight places each. D = the mean over the zombie's pixels of |l with it − l without it|, l as in step 7, pixels that don't differ included. The pixels are those the check run marks as that figure, never those that changed. None at all is "hidden", not a zero that passes.
   - *Marked for the owner* when D is under the pin's D times T(d) over the pin's fog share: warm 1, .99, .96, .89, 1.12; halfway 1, .98, .94, .85, 1.02; cold 1, .97, .91, .80, .88, by distance. Every pair is listed, the worst first, and the worst of each group are shown as pictures. No mean of places stands for them.
   - *Proof:* a table of figures by part and view, reviewed before the owner sees anything.
9. **The owner.** One page with the views side by side (without, proposed, study), the cloudless patch, the questions, and both builds to play, with their word for each distance.
   - *Proof:* their answers recorded with the values. Then the branch goes.

## C. After the trial
Each has a design and a review of its own. The first isn't this unit's: the lead gives it a place. They come in this order.
1. **Shade where things meet the ground,** which the owner named. What its design has to settle:
   - *Which facets get corners:* every natural facet within a metre of the foot of a wall, a trunk or a rock, whatever its light, with corners at the foot and at the shade's end. How many triangles that adds in the street and the wood is counted first.
   - *When a thing goes:* felled, dug or broken, it takes its shade along in the same picture as itself. The ground's mesh is made anew there, over a chunk's border too, for up to four chunks at a corner. Tests: a tree felled at a border, a wall broken at a corner, a bank dug under a rock, each against ground where the thing never stood.
   - *How deep:* corner darkening as blocks have it, never on the light at the place, so the check judges as before.
   - Then seeing and time are taken again as in step 8, since shade adds to shade.
2. **The backdrop of hills,** once the owner has chosen the haze and the join has been shown and timed.
3. **The last comparison,** after 1 and 2: the colours the owner chose and the dressed house, in pairs as in step 8, with a list of what still differs from the study. Only then does the look count as settled.

## D. What lands, together with the houses
Built anew in small reviewed steps and timed on the build it lands in:
1. states and the sun's height as content, with today's picture
2. shade with its floor and its signal, on everything
3. sky and haze
4. the tone curve
5. the three states and the close: all views and the night once more, and the owner's word
