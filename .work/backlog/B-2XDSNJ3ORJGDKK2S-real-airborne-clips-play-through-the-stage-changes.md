---
created: 2026-12-08
---

# B-2XDSNJ3ORJGDKK2S Real airborne clips play through the stage changes, not snap at them

## Why
When a figure first gets real airborne clips, from whichever source its rig ends up with (D-CY5FH4CY3BX7P2ZV leaves that open), it will not play them well: on the change from rising to falling the stage clock restarts and the clip swaps with no cross-fade, so the pose snaps at the apex; and a landing clip shows only under the fade back to the ground pose, so most of it is never seen.

## Notes
The airborne hold (task/locomotion, `table.rs` `DollState::advance`, `compose.rs` `Doll::compose_pose`) has one fade weight and samples one clip per support stage, which is right for the hold the player figure uses today. Real clips need a cross-fade between stages (a second weight, or the outgoing clip held while the next fades in) and a landing that plays at full weight before the ground pose fades back. Due with the first such clips, before a figure names a rising, falling or landing clip.
