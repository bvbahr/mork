---
status: accepted
date: 2026-12-04
read_if:
  - you write output from core worker threads into client memory
  - you stream or mesh chunks, or cancel work on disconnect
refs:
  - spike/workers/core/src/session.rs
  - spike/workers/core/src/pool.rs
---

# D-AHGQ7ATNXARUGNTS Core workers write into fixed slots of a client-owned session block, published once by the pump

## Context
The core does its heavy work on its own workers (D-WAITJHUJJGGWCIPM), and chunk and mesh output must land in memory the client owns, with per-slot state, variable-size output, cancellation on disconnect and nothing allocated after freeze. Only the API thread had written into session blocks before. The worker spike built the pattern under spike/workers and measured it on rob1 (D-RT4GMB2MWNBOLGCO).

## Decision
Workers write into fixed-capacity slots inside the client's session block. A slot's result is published once: by the pump that delivers its completion, and only then does the view show its data. Thread roles are types: an API-side handle and a worker-side handle, the worker side tied to its own completion ring. A disconnect never blocks; the session block is the client's again only when the view shows the session released, after Closed or Failed (D-VJ4AJBXXRDPTBKNA), and after shutdown the core refuses every call. Work is handed out through one mutex-and-condvar queue.

## Why
One publication point gives the client one signal to trust, and lets the real core add finishing writes without exposing them early. A worker index passed to the wrong ring corrupts it, so the roles must be enforced by the compiler, not by comments. Ring safety rests on two facts: a slot has at most one undelivered completion, and the FIFO queue with one job per worker at a time orders the consumer's read before reuse; a work-stealing queue would need the argument redone. A blocking disconnect would stall the client's frame. The single queue is simple and, at realistic job costs (70 µs and up), scaled near-linearly on rob1 from 9k to 59k slots/s over 1 to 8 workers. At near-zero job costs the pattern alone fell from 868k to 474k slots/s with more workers; the client thread's per-request condvar wake is the likely cause, not yet shown (B-JYU2O6CFKXEM5CLF). Slot cancel took tens of µs and session close a few hundred on rob1, bounded by the 512-byte block between cancel checks.

## Consequences
Streaming and meshing (slices 4 and the remesh work, B-H3LI5JQDJXQXSKY3) build on this pattern in the real core, taking the spike's open items with them. Fixed 64 KiB mesh slots were about 79% unused, so mesh storage needs sizing or paging there. Latency to ready follows the client's pump cadence, so the client pumps every frame.
