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
