---
status: accepted
date: 2026-12-28
read_if:
  - changing the order of terrain's passes, or adding a depth-only pass
  - terrain costs too much GPU before a dressed house in a flashlight's beam
refs:
  - client/src/terrain.c#terrain_draw
---

# D-WC3EV4QWY32RNZYO Trim is drawn before the blocks it hangs on, with no pass of depth alone

## Context
A dressed house before a player with a flashlight put terrain over its 7 ms on the reference machine: 8.8 ms at 4.5 m and 17.1 close up, against 6.3 and 10.8 without its trim. Trim was drawn last. Each slate and board lies just before a face of the block it hangs on, so that face had been shaded, with the beam's walk, for nothing.

## Decision
`terrain_draw` draws the trim's pages before the blocks', and ladders last. The depth test stays strictly nearer, and the blocks keep the faces that trim covers.

## Why
Measured on the reference machine (2026-12-28, 1280x720, midnight, one visit each; terrain's GPU ms, mean):

| Order | 4.5 m, flashlight | Close up, flashlight | Street by night, every house dressed |
|---|---|---|---|
| Trim last | 8.76 | 17.05 | 5.72 |
| Trim first | 7.23 | 11.15 | 5.70 |
| Depth first, all pages, then shaded | 8.15 | 11.06 | 7.92 |
| No trim | 6.27 | 10.81 | not measured here |

- **A pass of depth alone first** pays every vertex twice: over budget on the street, and 0.09 ms better close up. For the nearest rings alone it was not timed: with a cheaper walk little would be left for it to win.
- **Leaving out the block faces that trim covers** was counted, not built. It would save up to 193,000 shaded pixels at 4.5 m and 670,000 close up, where trim first saves 163,000 and 653,000, and needs a rule for which piece covers what, and the face back where the piece is left out afar or broken.

## Consequences
What is left close up is the walk's own cost, which no order takes away: about ten moves a pixel, on slates as on walls. The 4.5 m view is still over 7 ms with one flashlight until the walk is cheaper, and so is the porch's side of the house: 8.07 with trim first, 7.48 without any trim.
