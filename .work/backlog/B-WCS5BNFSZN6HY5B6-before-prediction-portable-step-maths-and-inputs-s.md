---
created: 2026-12-05
---

# B-WCS5BNFSZN6HY5B6 Before prediction: portable step maths and inputs stamped by latency

## Why
Prediction (slice 8) replays the server's step on the client, so the step must give the same result on every host and inputs must arrive when they are needed.

## Notes
- Movement and heading use the platform's sin, cos and hypot, which may differ between hosts and compilers.
- The client stamps each input for the tick after the last it heard; stamping by measured latency would keep inputs early under a slow link.
- The client already shows its own facing ahead of the server's echo: the walk keeps it and takes the server's only once, at the join (client/src/walk.h#Walk). Prediction generalises that, and must also take the server's facing when the server sets it (teleport, respawn) (overarching review 33, finding 1).
