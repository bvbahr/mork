---
date: 2026-12-14
read_if:
  - you gate a scripted action or a measured leg on the view being ready
  - you read build or worker-latency figures taken soon after a join
refs:
  - client/src/settle.c#settle_view_settled
  - client/src/settle.h
---

# L-4FEEEE7B4GDT2PWT A view that is playable and near-meshed has not settled: coarse meshing drains for seconds after

## Observation
On the reference machine at rtt-100, frame-build's builds made once playable and near-meshed had latched (af39b39c) were judged against a worker queue seconds deep: 20 of 45 unjudged, waits up to 2.25 s, worker latency p99 2.75 s. Coarse meshing was still draining the join's backlog for 2–3 s. Waiting for the settled view as well (7d95b930) took that to 1 of 49 unjudged, wait max 8 ms, worker latency p99 125 ms, with stalls dropping from 213 to 0.

## Why it matters
Playable means a player can stand and walk. It says nothing about whether the workers are idle, so anything judged against the worker queue right after a join reads the join's backlog: build prediction, edit latency, worker latency. It stops being true if coarse meshing gets its own queue, or a priority below near and edit work.
