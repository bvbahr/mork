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

## Why
One publication point gives the client one signal to trust, and lets the real core add finishing writes without exposing them early. The roles are enforced by the compiler, not by comments, as a write from the wrong side corrupts a slot without a sign. What makes a slot safe is that it has at most one job or undelivered completion, and that the locks a job and its completion pass through order the writes before the reads. Neither the order in which jobs are taken nor which worker takes one is part of that argument, so a second queue or another order needs no new one; a slot with two jobs out would. A blocking disconnect would stall the client's frame.

One lock is simple and, at realistic job costs (70 µs and up), scaled near-linearly on the reference machine from 9k to 59k slots/s over 1 to 8 workers. That was the spike, with one queue and a completion ring for each worker, neither of which the core has now. At near-zero job costs the pattern alone fell from 868k to 474k slots/s with more workers; the client thread's per-request condvar wake is the likely cause, not shown (B-JYU2O6CFKXEM5CLF, not pursued: no contention at real job sizes). Slot cancel took tens of µs and session close a few hundred there, bounded by the 512-byte block between cancel checks.

## Consequences
Streaming and meshing build on this pattern in the real core (D-F63WDL4UOI764WSK). Fixed 64 KiB mesh slots were about 79% unused, so mesh storage is paged (D-ZS43UVPNS5JBWJAV). Latency to ready follows the client's pump cadence, so the client pumps every frame.
