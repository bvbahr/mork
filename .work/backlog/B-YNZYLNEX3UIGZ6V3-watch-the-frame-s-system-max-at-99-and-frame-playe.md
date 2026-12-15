---
created: 2026-12-14
---

# B-YNZYLNEX3UIGZ6V3 Watch the frame's system.max at 99 % and frame-players' worker latency after the performance anchor

## Why
The performance anchor 20261214T205359Z-scenarios held every budget, but frame-unsynced.system.max reached 2971 of 3000 us (2087 at the balanced anchor), its peak a 2.9 ms terrain cull while the cull's p99 improved, and frame-players.worker-latency.p99 rose to 2.98 s from 1.82 s with the queue's peak at 5188 jobs against 3889 while each job got no slower. Astra read the first as a tail spike and the second as queueing; neither is proven yet. The next scenarios runs tell whether system.max stays at the budget's edge and whether the worker queue grew with predict-build's and zombie's work.

## Done-when
- two more scenarios runs on the reference machine at performance show frame-unsynced.system.max under 95 % of its budget, or a cause for the spike is named
- the same two runs show frame-players.worker-latency.p99 back near the balanced anchor's 1.82 s, or a cause for the rise is named

## Notes
- From task/power-rule (U-Q4HJUFHVI5HIB7DK), its performance run and astra's review.
- Owner, 2026-12-15, sheet 2026-12-15-owner-gates (system-max-99 = watch): keep the budget; watch the next two scenarios runs.
