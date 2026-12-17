---
status: accepted
date: 2026-12-16
read_if:
  - you see the server's memory grow under network load
  - you prepare a public server
  - you upgrade, patch or replace Quinn
refs:
  - core/src/net/socket.rs#endpoint_on
  - server/tests/allocation.rs#steady_ticks_allocate_nothing_on_the_sim_and_generation_threads
  - core/src/net/conditioner.rs#ConditionedSocket
---

# D-BAAAVMG4ECFKHPOK Quinn's endpoint event queue and draining connections stay unmeasured until a problem shows

## Context
Quinn queues endpoint-to-connection events on an unbounded channel before flow control, and a closed connection can keep transport state after its serving task lets go of its place; mork's own limits bound neither fully (B-64H7VMQE23TACTO5, dropped with this decision). The owner had asked on 2026-12-13 to measure Quinn's memory before deciding whether to change the transport.

## Decision
No measurement of it is planned. Patching Quinn to cap the queue, limiting incoming packet rates in front of it, or changing the transport is reconsidered only if a problem appears (owner, 2026-12-16, drive-calls/2026-12-16-followups, bl-64h7-quinn = drop-measurement).

## Why
Game-facing work comes first (owner, 2026-12-15), which holds new measurement work, and no excessive memory use has been seen.

## Consequences
Quinn remains part of the measured network-runtime exception (D-PSG42SGCEEZ762OS, D-NQZOY45L24TQMRQ7). The owner dropped separate measurement of the endpoint queue and draining connections, not the existing network-worker regression checks. Where the queue sits in Quinn's source is on B-64H7VMQE23TACTO5 in git (`dev-proc dig B-64H7VMQE23TACTO5`), and the options for a fix are on the sheet. The link conditioner's slots are a second, diagnostic exception outside the declared blocks, and a footprint taken with conditioning on is not the declared one (D-5GE36AMQMQJWMP4R).
