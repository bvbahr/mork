# Plan: from what is built to the study's pictures

The owner, 2026-12-26: the buildings are "a far cry from the study spike's visuals", and "how do we close the gaps?". The game got its parts by how they work (ground, map, trees, houses), and each was shown in the old light and colours. The page with the pictures is `gpc21:/opt/coding/share/mork/looks-gap/gaps.md`. It is revised after two reviews (`plan-review.md` and `sheet-review.md` in the same folder).

## The gaps
A wood and crags were pictured in the study's trial and in the game from similar spots of the generated world. The trial's pictures are of its second round, so some trees and rocks differ too: they show the direction and prove nothing about one part alone. The order of the table is the lead's judgement from the pictures. The owner ticked all of it but the lights of the night (D-T6FSI57Y5MLYEZMS, 2026-12-27; rock underfoot was agreed before).

| Gap | In the game today | What closes it | Where it stands |
|---|---|---|---|
| Light and air | shade by a fixed direction, fog in one blue | sun by the hour, sky with clouds, haze in the sky's colour, tone curve | designed in task/air-and-sun for the old ground; the design is redone first |
| Colours | a lawn's green, orange wood; roof and wall read as one mass | muted colours, and roof, wall, timber and stone told apart | houses: the study's now (D-PYB3BRO67XFTAJRG); landscape: pictures of three palettes in today's light, next |
| Growth | bare ground | tufts, by country | B-YO4RZZJMKAMLHLQA |
| Shadows | none; trees and houses don't sit on the ground | first shade where a thing meets the ground, then shadows the sun throws | B-OWPXBYD46VLIJD76 |
| Houses | stepped roofs, bare openings | slates, eaves, frames, shutters, porch, chimney | chosen 2026-12-27 (D-PYB3BRO67XFTAJRG); the slanted block's design is next, in task/roof-shape |
| Country underfoot | one green everywhere | rock as the ground of crags and mountains | agreed, task/playable-ground's PLAN.md |
| Lie of the land | the farmhouse pictured has no hills in sight | first a backdrop that is only drawn, which the owner proposed; then perhaps real hills | B-3VLDGTE35C5JTYEF; real hills, which change the generator, in B-BPDRBGJ422BY7RGN |
| Yards and rooms | empty | fences, poles, signs, crates, furniture | B-NQME7RKMOIVHQTJ7; cars are milestone/vehicles' |
| Lights of the night | a flashlight | lit windows, a torch one sees burning | B-YAXJ2VYMKUJ6PGHT |
| Figures | stand-ins | the actual zombie, clothed persons, the other kinds | B-ARIORD4A2PNHMEW3 |

## Two roads, kept apart
Main doesn't wait for the pictures. The owner's order (D-T6FSI57Y5MLYEZMS): the ground first, then houses and light together. Clothed people were ticked with the zombie; no unit makes them yet.

The parts are branches on top of each other (new-ground, woods-and-rocks, building-plans). Once a lower one is on main as the squash S of its tip B, the branch above takes it in by `git merge <B>`, `git merge -s ours <S>`, then main; main straight away conflicts wherever both changed a line. This holds only if `git rev-parse <S>^{tree} <B>^{tree}` gives the same tree twice (tried by the horde's lead in a small repository, 2026-12-27). It is done by hand: the planned `mise run land` (task/main-free-during-ci) has nothing for it, but shows such a merge and asks to have it confirmed. The merge of B can hold a resolution made by hand, which the merge of S then hides, so look at `git show --remerge-diff` of both first.

**To main**
1. *Ground, trees and rocks,* by way of task/woods-and-rocks: the owed fixes (aim mark, a block looks like what it is, rock as ground, damage marks, boulders, everyone's blows), hordes on facets, the lists "Before main", the measurements, and the word of the horde's lead. Until the houses come, the plain boxes stand in their places.
2. *Houses and light together,* the light in task/air-and-sun's reviewed steps and never the trial itself. The houses need the owner's yes to roof and trim (given) and to rooms, stairs and exits (in the first finished house), and frame, chunk and load times hold in a street of the town. Before that, hordes are checked to come out right round the new houses, the order of a square's buildings is pinned, and a broken house is still broken after a reload. task/wall-finish's criterion 2 asks for the finish and the new light in one build, which is this one.

**To the pictures,** beside it, as slots come free
1. The houses' roof and trim are chosen: the slanted block's design, then the build. The landscape's colours are tried beside it. One building is then finished for them to walk through; the other four follow at their word on rooms, stairs and exits.
2. The light's trial on the chosen colours, and shade where things meet the ground if it is cheap.
3. Growth, the sun's shadows, the backdrop of hills (B-3VLDGTE35C5JTYEF), yards. Lights at night come last: the owner didn't tick them.
4. The zombie's design and the clothes go alongside, since they hang on nothing above.

The owed fixes are never put off for this road.

## The light's trial: what its design must settle first
task/air-and-sun was designed for main's blocks. A revised design is reviewed before any code:
- **One rule of light for everything drawn:** blocks, dug faces, facets, slopes, trees and rocks, figures, cracks, finish and damage marks. Today a facet's normal is boiled down to one share in the vertex stage (`v_face`, terrain.c), which can't carry a coloured light from a moving sun. Trees have a shader of their own with a sun of their own (plants_render.c). The light check can't tell a tree's broken flashlight from a figure's (P7, task/woods-and-rocks).
- **One pinned commit** of the branch where ground, trees and houses stand together. It has the chosen colours, and from it come two: without the light, and with it. Seed, camera, hour, bodies, damage, lights and view settings are the same. Pictures from main are history and no yardstick.
- **What lands** is built anew in small reviewed steps, and measured on the build it lands in.

## What each step is held to
- **The same cameras.** Farmyard by day and by night (`look-things/rural-warm.png`, `rural-night.png`), hillside (`look-facets/day-slope-warm.png`), wood and crags (`woods-and-rocks/hills-wood-warm-day.png`, `crags-warm-day.png`), a view from a height and a walk towards a village, where roofs turn to steps and windows vanish today, with a broken roof among them. What still differs is written down.
- **Play.** A played night, zombies at the five distances, flashlight on and off, all three states of the ambience, in a wood and against a wall; a cave, a tunnel and a closed room stay dark. Aim mark and damage marks still stand out. Done again after shadows, growth and figures, since shade, haze and tufts add up. A zombie sees through all three: whether that changes is the owner's to say, and no matter of drawing.
- **What breaks.** Felled, broken or dug, a thing takes its shadow with it. For each thing in a yard it is settled what it does before it is built.
- **Time,** on the reference machine at the measured view (128 × 48 m), with the shipped one (128 × 96 m) reported beside it. The new zombie is measured in a crowd that moves.

## What is known about time
p99 on the reference machine, of 7 ms for terrain, 4 for figures and 14 for the frame. The scenes differ, so the figures can't be added or taken from each other.

| Scene | Terrain | Figures, or the study's models | Frame |
|---|---|---|---|
| New ground, open road by day | 2.2 | 0 | 3.8 |
| New ground, in a wood by day | 2.5, trees 1.0 | not reported | 4.8 |
| New ground, in a wood by night with a flashlight | 4.0, trees 2.6 | not reported | 7.9 |
| New ground, a horde at arm's length by night | 2.2, hidden by the horde | **7.7** | 11.5 |
| Old ground, a lit crowd farther off, walls with the finish | 6.9 | 2.9 | 11.3 |
| Study, the chosen look, all its buildings, a car and four posed figures close by, by day | 4.0 | models, not figures: 2.4 more than without them | 10.5; 4.0 without look and models, 8.1 without models |
| Study, a farmyard by night with a torch | 5.0 | models, not figures: 1.6 more than without them | 11.3 |

The open road and the wood by day make the trial promising, and prove no more. Not measured: a lit street of houses, a lit slope with nothing before it, a horde in either. The horde at arm's length is over its share before any new light (B-P7NVUMM65PAO6QLC). The 7.7 there was probably measured before the whole horde had arrived. The horde's lead measured anew on main, 2026-12-27: 7.21 of the 4 ms for a lit horde that has reached the player, 5.04 drawn nearest first, 4.11 with the coarser zombie, a sixth of the triangles (`gpc21:/opt/coding/share/mork/horde-arms-length/figures.md`). So the new zombie's triangles count: the design of the actual one and its clothes tells the horde's lead before its finest level grows past the 528 vertices of today's stand-in.

## Before worlds are kept
Real hills by farms, yard things with a body and rock as ground change what the generator makes. They raise its version and are weighed before the first real worlds. Light, colours, tufts, shadows and the backdrop change no world and can come at any time.
