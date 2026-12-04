---
created: 2026-12-05
---

# B-WCS5BNFSZN6HY5B6 Before prediction: portable step maths and inputs stamped by latency

## Why
Prediction (slice 8) replays the server's step on the client, so the step must give the same result on every host and inputs must arrive when they are needed.

## Notes
- Movement and heading use the platform's sin, cos and hypot, which may differ between hosts and compilers.
- The client stamps each input for the tick after the last it heard; stamping by measured latency would keep inputs early under a slow link.
