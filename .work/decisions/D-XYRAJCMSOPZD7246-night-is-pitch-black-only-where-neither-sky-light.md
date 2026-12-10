---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you change how night or the sky's light looks or is perceived
  - you edit a day phase's sky values in content
  - you add perception or stealth that depends on darkness
refs:
  - core/src/world/light.rs#perceived
  - core/src/content/time.rs#PhaseContent
  - client/src/sky.h#SKY_GLSL
  - content/packs/mork.day-cycle.libsonnet
---

# D-XYRAJCMSOPZD7246 Night is pitch black only where neither sky light nor a light source reaches; sky light that reaches is at least the phase's floor

## Context
Amends D-DN5S2O3ILYK6OQWP and revises slice/night's unlit-black call. The owner's night-tune answer (look D, 2026-12-10): "moonlight is not unlit … pitch black is only when there are no ambient light nor light sources", with night-vision devices in view, which need dim shapes and shadows to show at night. Before it, an overhang or a cave's mouth by night drew at the sky's scaled level, which the even curve draws near black.

## Decision
- Each phase of the day in shared content has a sky floor, from 0 to its sky level, going through the day like the level.
- Sky light that reaches a voxel at all is perceived and drawn at no less than the floor; a voxel no sky light reaches gets nothing from the sky.
- D-DN5S2O3ILYK6OQWP's "night is black without light" reads "black where neither sky light nor a light source reaches".
- The base day's floors are content (`mork.day-cycle`): by night the owner's pick, by day one no reaching sky light is below.

## Why
- An overhang or a cave's mouth by night is moonlit, dimly; a sealed cave is not, so darkness keeps its meaning where it matters.
- The sim takes the floor as the picture does, one model, so the picture stays never darker than the sim and a moonlit overhang is perceived at the floor; whether that level counts as seen is the perception threshold's.
- Level 2 is the owner's pick of the night-floor shots (floors 1, 2 and 3 against main, drive-calls/2026-12-10-night-floor): shapes show under shelter at half the encoded brightness of open moonlight, so shelter still reads as shadow, where a floor of 1 draws them at 0.07 encoded, barely there.
- The floor is content, so a moonless night or another game sets its own.

## Consequences
- A sealed cave stays black by day and night.
- A voxel the sim gives no sky light fades to black across the corner blend even where the old picture drew a fringe at its floor.
