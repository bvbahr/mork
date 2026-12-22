---
created: 2026-12-22
---

# B-NIKSHUZMLFODZ4J3 perf: a near horde in the lamp's light is over the actors' share of the frame

## Why
With the carried beam on a horde around the player, drawing the actors takes 4.95 ms (p99) of the GPU on the reference machine, against a limit of 4.0 (crowd-d256-night-near-lit at 569b85cd). Beside the beam it takes 3.62. A horde night is played in this frame, so rung 6 cannot hold its limits until this is mended or the owner moves the limit.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
perf. Before rung 6 judges its frame.
- The cost is thought to be the beam's walk for each lit pixel of a zombie; nobody has isolated it. Measure that first.
- Zombies behind the eye are drawn though nobody sees them; four in five of this horde stand in front, so leaving them out may not be enough.
- How dense a horde the frame must hold is with the owner (drive-calls/2026-12-22-near-horde of the shelf).
