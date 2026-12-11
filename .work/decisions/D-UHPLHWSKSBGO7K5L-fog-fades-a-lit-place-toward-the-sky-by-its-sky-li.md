---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you change how fog or the sky's colour is drawn
  - you change what the never-darker rule or its check covers
refs:
  - client/src/sky.h#SKY_GLSL
  - client/src/light_check.h#LIGHT_CHECK_GLSL
  - core/src/content/view.rs#FogContent
---

# D-UHPLHWSKSBGO7K5L Fog fades a lit place toward the sky by its sky light, and is outside never-darker

## Context
By day fog faded every lit place toward the sky's colour, so a glowstick-lit tunnel hazed to pale blue at a distance, deep where the sky never reaches. The owner judged before and after shots on the reference machine's GPU (drive-calls/2026-12-11-cave-fog: a lit tunnel and open ground by day, fog pulled to 2–14 m) and picked darken.

## Decision
- Fog fades a lit place toward the sky's colour as bright as the place's sky light is drawn under a full sky; a place no light reaches still fades to black.
- Over the fog's last stretch the colour it fades toward turns to the sky's own, whatever the sky light (Consequences).
- Fog is outside the never-darker rule of D-DN5S2O3ILYK6OQWP and D-XYRAJCMSOPZD7246: those hold the light a surface is drawn by, before fog, and the check judges that light (light_check.h), not what fog makes of it.

## Why
- Short of the fog's last stretch, a cave lit by blocks or a glow fades into the dark around it, not into a haze of the sky underground, the darkness the game rests on (D-DN5S2O3ILYK6OQWP); over that stretch the view's edge is hidden instead, even where a lit place has no sky light (the owner, 2026-12-11, soften).
- The sky's colour already carries the hour, so the place's sky light is taken under a full sky: open ground fades to the sky at every hour, as before, and night is not darkened twice.
- Fog is distance, not light: the picture hides nothing the game exposes nearer than the fog, and at the fog's end everything is hidden anyway, whatever colour it ends in.

## Consequences
- A place lit by blocks or a glow, with no sky light, fades toward black through the fog, by day too, as a place with no light at all does, until the fog's last stretch.
- Over the fog's last stretch, a content share (`fog.to_sky`, `core/src/content/view.rs#FogContent`), the colour turns to the sky's whatever the sky light, so terrain the sky only partly reaches (overhang undersides, cave mouths) melts into the sky where the view ends instead of outlining that edge a few levels darker (the owner, 2026-12-11, terrain-cull sheet: soften; task/fog-soften, U-E3FTVRSC4XTMNAUQ). A lit place no sky light reaches turns toward the sky there too; the level-0 ramp keeps its edge with unlit places continuous.
- Each terrain and actor fragment evaluates the light curve once more; the standing frame run on the reference machine measured it against its merge base and the scenarios against main, both inside their spread (`dev-proc dig U-FCCEKJST2FFYWIZF`).
