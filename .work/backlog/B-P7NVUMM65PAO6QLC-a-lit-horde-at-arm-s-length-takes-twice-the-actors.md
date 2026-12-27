---
created: 2026-12-26
priority: '1'
---

# B-P7NVUMM65PAO6QLC A lit horde at arm's length takes twice the actors' share

## Why
A horde that has reached the player at night fills the screen, and that is where it is dearest. On the new ground (34861acd1, one run on rob1, 720p, one flashlight, 248 zombies that walk up to a standing player) the actors take 7.8 ms at p99, drawing and upload together, of their 4 (D-CBCY4M2MH23FPM7A). The whole picture takes 11.4 of 14, as the terrain is hidden behind them. The lit bench on main stands farther off and takes 3.04. The flashlight's walk is not it: in the measured window at most 4 actors walked for want of a shade record. So it is lit pixels and bodies drawn over one another.

## Done-when
- The same view is measured on main's ground, five runs, with how much of the screen the zombies fill, so closeness is told apart from the ground.
- Drawing nearest first is measured in that view beside table order, five runs each in turn.
- The actors stay within 4 ms at p99 there, or the owner has the figures and has ruled.

## Notes
- The view: content set `trial-new-ground-d256-night-lit` and `hordeServer`'s `arcDeg` (content/sets/horde.ts), FrameRun `NEW_GROUND_D256_NIGHT_LIT`, gate `DrawnLit`, client option `--hand 1`, all at 34861acd1 on task/new-ground-draw. For main: `base` in place of `newGround`, spawn and eye on flat ground.
- What would show that the ground has a part in it: actors well under 7 ms on main's ground with the zombies filling about as much of the screen.
- Nearest first was measured once, at a distance (rough-crowd, 2026-12-24): 0.19 ms cheaper, and 1 to 5 single pixels changed in some 170 frames of 1,000, where two bodies meet at equal depth and the last one drawn wins. It was left out because that change was held to not one pixel; neither pixel is the truer one.
- Three runs on the new ground (34861acd1, rob1, p99 medians): actors drawing 7.71 ms (7.65 to 7.97), terrain 2.19, whole picture 11.46. The lit bench on main in the same turn: 2.86, 6.62, 10.94. The zombies fill an estimated 85 to 90 % of the screen, against 20 to 25 % on the bench (judged from pictures). Report: gpc21:/opt/coding/share/mork/new-ground/timing/second-times.md.
- Two causes are possible and must be told apart: pixels drawn over one another, and vertices. All 249 are drawn in the finest level there, 740 to 750 thousand vertices, against 129 of 256 on the bench. Nearest first answers only the first; the second would ask for a coarser level by rank, not by distance alone.
- A test of the cause, set before any run: the same horde held 4 to 8 m from the eye. Its vertices stay the same, so actors under 4 ms there says it is the pixels; 5 or more says it is not them alone.
- The new zombie's finest level has 528 vertices and 264 triangles (22 boxes, counted in its model file, not in a run), today's 3,005 and 1,503. If vertices are the cause, it takes five sixths of them away by itself: 249 of them are about 131,000. If it is overdraw it changes little, and the draw order is what helps.
- Measured on main's ground, 2026-12-27 (5755ebd88, rob1, p99 of actors and upload, 4 allowed): 7.21 ms in five runs (7.15 to 7.28), 5.04 nearest first (five), 4.11 with zombies at the coarser level (three), 4.02 for the same horde seen from 7.5 m off (three). By the rules set before the runs, triangles or pixels stays open: the coarser horde filled 55 % of the picture against 66 %, and the view from 7.5 m fell between 4 and 5 ms. Read together the rows suggest about half each. The 7.71 ms above was probably of a horde that had only partly come: the server runs about 135 ticks before the player joins on rob1, and the zombies wandered off meanwhile. The page: the shelf's horde-arms-length/figures.md. Next: nearest first together with the coarser level, a stand-in for the new zombie; nearest first becomes the order on main.
- Nearest first is the order on main since 901c445d (review by astra, one fix round). The bench there: 5.04, 4.97 and 4.97 ms at d670cf8cc, 5.04 with the horde arrived in 2,099 of 2,713 frames at d582fe7c0. The standing crowds hold: d256-near 3.13, night-near 3.00, night-near-lit 3.06. Nearest first together with the coarser level, the stand-in for the new zombie (48fb4e222 on trial/horde-arms-length): 2.13, 2.11 and 2.10 ms, which by the rule set before the runs holds the limit. It is a stand-in: it fills 11 points less of the picture, so the new zombie itself is measured here when it comes. Until then the view is about 1 ms over, and horde-d256-night-lit has no row in trials.json: it gets one with the new zombie.
