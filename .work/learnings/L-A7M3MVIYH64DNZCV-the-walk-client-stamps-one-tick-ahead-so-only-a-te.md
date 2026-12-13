---
date: 2026-12-05
read_if:
  - you change how the client stamps or sends input
refs:
  - client/src/walk.c#walk_step
  - core/src/predict.rs#Schedule::claim
---

# L-A7M3MVIYH64DNZCV Predicted walk now stamps across the RTT lead window; out-of-order stamping remains uncovered

## Observation
Before predicted walking, the walk client stamped one tick ahead, and over 10 s of eight walkers on the reference machine gave no late and no refused inputs without reaching the full lead window. With predicted walking (`core/src/predict.rs#Schedule::claim`), the client stamps across the RTT-derived lead window up to the server's allowed lead, skipping duplicate target ticks.

## Why it matters
The lead window, the input queue's size and the rule that a stall refuses nothing (D-WOOMKLKSYA4SIZUH) are exercised across the full lead window by both predicted clients and test clients; a client that stamps out of order remains the case nothing covers.
