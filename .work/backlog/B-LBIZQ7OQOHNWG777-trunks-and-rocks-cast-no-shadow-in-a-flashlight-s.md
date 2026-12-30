---
created: 2026-12-29
---

# B-LBIZQ7OQOHNWG777 Trunks and rocks cast no shadow in a flashlight's beam

## Why
The box a flashlight's beam is drawn from (`OpacityBox`, `core/src/world/cone.rs`) holds the opaque voxels round the eye and no plants. So a trunk or a rock takes a flashlight's light but casts no shadow in it: the ground, the zombies and the trunks behind it are lit as if it weren't there. In a wood by night that shows most.

It is the drawing's half of what B-CV7WXXS56ECWPYQD says of what zombies see.

## Done-when
- The owner has said, from pictures of a wood by night, whether trunks and rocks are to cast shadows in a flashlight's beam
- If yes: they do, nothing is drawn darker than the sim has it (D-DN5S2O3ILYK6OQWP), and two flashlights in a wood hold the frame's budgets on the reference machine

## Notes
- Found by reading the code; no picture of it has been made for this item.
- Whether the sim's light knows plants decides how much may be shaded at all, so take both halves together. A trunk is thinner than a voxel's bit can say.
