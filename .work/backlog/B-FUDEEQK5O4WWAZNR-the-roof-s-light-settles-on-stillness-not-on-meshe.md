---
created: 2026-12-10
---

# B-FUDEEQK5O4WWAZNR The roof's light settles on stillness, not on meshes of the heights held

## Why
server/tests/world.rs's roof scenario calls the light settled after a run of still frames once the client holds the server's heights; on a loaded host the client's meshes lag longer than that, and the lossy roof fails "the roof darkens the surface" in the full suite while passing alone (seen by task/ci-margin and task/spawn-standing on main). Settle on the meshes being of the heights held.

## Notes
From task/ci-margin. Related to B-LCRKFUSRH743OFQ5 (wall-time bounds on a loaded host).
