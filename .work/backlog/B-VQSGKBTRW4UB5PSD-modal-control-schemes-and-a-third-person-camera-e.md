---
created: 2026-12-10
---

# B-VQSGKBTRW4UB5PSD Modal control schemes and a third-person camera (e.g. driving a car under a chase cam)

## Why
The owner, 2026-12-10, while mouse look was being built: control will be modal (on foot, driving, later others) and the camera must allow third person, a chase cam for a car being the typical case. Keep it in mind now so input and camera code built today do not assume one scheme and the first-person eye.

## Notes
- What a scheme is: which inputs it takes (keys, mouse, later pads), what they mean (walk and look vs steer and throttle), and which camera rig follows; bindings stay content (B-VXMLRC5DXCKQLQL7, D-UHPSJ722ZYLIDYK3).
- Camera rigs: the first-person eye today; third person orbiting the avatar; a chase cam trailing a vehicle with lag and collision against terrain.
- task/mouse-look (U-VSP7N4LSHMMMQW4I) routes mouse deltas into a turn asked for (`client/src/turn.h#Turn`) that the scheme in use spends, not straight into the avatar's yaw, as a seam for this.
- Vehicles and what drives them are a game design call for the owner before a unit starts.
- Ruling (2026-12-15, keep, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): keep the note; vehicles are decided separately before any work on them. The owner: "it's not a question of 'if' - it's 'when'", so input and camera code must not assume one scheme or the first-person eye.
