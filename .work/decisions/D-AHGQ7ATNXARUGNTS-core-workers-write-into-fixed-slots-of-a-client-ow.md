---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you write output from core worker threads into client memory
  - you stream or mesh chunks, or cancel work on disconnect
  - you add a kind of job to the pool, or change the order it hands them out in
refs:
  - core/src/session.rs
  - core/src/workers.rs#Pool
  - core/src/workers.rs#JobQueues
---

# D-AHGQ7ATNXARUGNTS Core workers write into fixed slots of a client-owned session block, published once by the pump

## Context
The core does its heavy work on its own workers (D-WAITJHUJJGGWCIPM), and chunk and mesh output must land in memory the client owns, with per-slot state, variable-size output, cancellation on disconnect and nothing allocated after freeze. Only the API thread had written into session blocks before. The worker spike built the pattern under spike/workers and measured it on rob1.

## Decision
Workers write into fixed-capacity slots inside the client's session block. A slot's result is published once: by the pump that delivers its completion, and only then does the view show its data. Thread roles are types: an API-side handle and a worker-side handle. A slot belongs to a worker from the push of its job to the push of its completion, and to the API thread otherwise. A disconnect never blocks; the session block is the client's again only when no job of any kind is in flight and the view shows the session released, after Closed or Failed (D-VJ4AJBXXRDPTBKNA), and after shutdown every call is an error. Work is handed out under one lock, and completions come back through queues that the workers share, each under a lock of its own.

A flashlight's shading goes ahead of ordinary work, so that a shadow is ready within a frame, and gives way after a bounded run of its own so that the ground still loads. It is counted apart: it takes no ordinary task's place and does not keep a view from being at rest, as a breathing zombie in a beam would for ever. It holds the session block all the same.

The boxes of the beams go ahead of the other ordinary work too, but behind the shading: on ground being built a box asked for last trails its holder by the whole queue. That holds for every beam's and not the player's own alone, as only two boxes are out at once: with eight players on new ground, two of the others' behind a burst of meshes kept the player's own from being asked for, and its light stood still for 2 s. A box is an ordinary task in all else. Two never go in a row while another task waits: shading that never stops leaves one turn in 32 to ordinary work, by when the next box is due, and no ground would load. Two in a row is no bound on the workers' time, though: a box takes some 8.8 ms of a worker in a burst and a mesh or a chunk 0.5. With every box asked for at once, eight players' new ground came 1.6 to 1.75 times as late as with the boxes at the queue's end (reference machine, 2026-12-29), so while much ordinary work waits another player's box is asked for only 250 ms after its last. Its light then trails by what its holder walks in that time. The own is never held back, nor is a light's first box. "Much" is 256 tasks, some 60 ms for two workers: runners on ground that is all there never had as many waiting, only as new ground came in. What a box can still wait for is the job each worker has begun, and a queued task and a box before it.

Measured with eight running onto new ground, three runs with the 250 ms and three with the boxes at the queue's end, in turns on the reference machine at 00a0f4c6a (2026-12-29):

| | with the 250 ms | at the queue's end | bar set before the runs |
|---|---|---|---|
| 14,000 meshes there, s | 8.35, 8.25, 8.30 | 7.20, 7.08, 7.29 | 1.35 times by the means: 1.15 |
| 14,000 chunks there, s | 4.87, 4.68, 4.93 | 4.31, 4.24, 4.64 | 1.35 times by the means: 1.10 |
| own light's trail at p99, m | 0.17, 0.17, 0.17 | 4.65, 4.86, 5.07 | under 0.2 |
| others' longest wait, ms | 484, 489, 762 | 2,760, 3,555, 4,724 | about 400: missed, and accepted |

The bar for the others' wait was missed, and accepted (the lead's ruling). Its counter runs until a light's box fits the place of its holder, so it runs on through the next 250 ms where the holder has moved on while the box was built; the 762 ms has two new boxes in it. What the bar was there to prevent, a light that stands still, does not happen: from one new box shown to the next it is 286 ms at most, and no light trailed by more than 1.32 m in the burst. That second count was chosen after the runs. A light switched on in a burst had its first box in 20 ms at most over 14, and in 387 and 1,626 ms at the queue's end. On the join with the shared branch (c80079f1c), one run: 14,000 meshes at 8.91 s and 14,000 chunks at 5.22, the own light's trail 0.17 m at p99, box to box 274 ms at most, by the first counter 739; no light trailed by more than 1.47 m in the whole run, 1.31 in the burst.

## Why
One publication point gives the client one signal to trust, and lets the real core add finishing writes without exposing them early. The roles are enforced by the compiler, not by comments, as a write from the wrong side corrupts a slot without a sign. What makes a slot safe is that it has at most one job or undelivered completion, and that the locks a job and its completion pass through order the writes before the reads. Neither the order in which jobs are taken nor which worker takes one is part of that argument, so a second queue or another order needs no new one; a slot with two jobs out would. A blocking disconnect would stall the client's frame.

One lock is simple and, at realistic job costs (70 µs and up), scaled near-linearly on the reference machine from 9k to 59k slots/s over 1 to 8 workers. That was the spike, with one queue and a completion ring for each worker, neither of which the core has now. At near-zero job costs the pattern alone fell from 868k to 474k slots/s with more workers; the client thread's per-request condvar wake is the likely cause, not shown (B-JYU2O6CFKXEM5CLF, not pursued: no contention at real job sizes). Slot cancel took tens of µs and session close a few hundred there, bounded by the 512-byte block between cancel checks.

## Consequences
Streaming and meshing build on this pattern in the real core (D-F63WDL4UOI764WSK). Fixed 64 KiB mesh slots were about 79% unused, so mesh storage is paged (D-ZS43UVPNS5JBWJAV). Latency to ready follows the client's pump cadence, so the client pumps every frame.
