---
date: 2026-12-12
read_if:
  - interpreting an unsettled actors or view trial
refs:
  - tools/harness/src/trial/walk.rs#CONFIRMS
  - tools/harness/trials.json
---

# L-3JBCEEU4W7AHIAAA A worst-frame boundary can flip while percentiles hold steady

## Observation
On the reference machine at 8fc9e5ef97, 192 and 256 actors each failed one run of five. The only breaks were actors-pump maxima of 3.38 and 3.20 ms against 3 ms, with pump p99 upper bounds of 1.871 and 2.463 ms. GPU p99 varied by at most 0.03 ms within either rung. At 85ccf750cb the 160 m view broke four runs of eight on terrain-upload before sector culling; one also missed the join budget.

## Why it matters
A single frame can flip a run while its percentiles look stable. Three confirmations can leave either boundary unsettled. A maximum counts neither the number of slow frames nor the likelihood of another break; even a five-run split is not a hitch rate.
