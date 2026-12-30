---
created: 2026-12-28
---

# B-TMYWVZJIDGW5XSVL Others' bodies on a slope: feet, the light in the hand, and asking the ground each frame

## Why
Other players and zombies are only lifted to the slope under their middle (`set_render_y_offset`, capi/src/remotes.rs). Three things follow, found in the review of the prediction's third step and still so on 2026-12-28 (`new-ground/triage-2026-12-28.md` on the shelf):
- Their feet don't bend with the slope: on 30 degrees the uphill foot goes a few centimetres into the grass and the other hangs a little.
- The light in a walker's hand stays at the height the server told, not at that of the body as it is drawn.
- Each walker asks the ground anew every frame, also one that stands still or isn't seen: 0.8 ms at p99 for 256 on a dug-up slope, on the loaded build host. The reference machine hasn't timed it apart.

Looks and a little time, nothing that stops play.

## Done-when
- On a slope of 30 degrees both feet of a walker meet the ground in a picture
- The light in a walker's hand is drawn from the hand, on a slope too
- A walker that stands still or isn't seen costs no question of the ground, or a run on the reference machine shows that it needn't matter

## Notes
TODO
