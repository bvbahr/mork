---
date: 2026-12-28
read_if:
  - you write a test through the C API that asks what a call sent
refs:
  - core/src/net/client.rs#drive
---

# L-R2QQLCL74AYZI2IV A C API test can't read the commands of a core made by init, since the network runtime takes them

## Observation
The client's core made by `init` starts its network runtime, which takes the commands off their queue at once. So a test through the C API that looked in the queue for what a call had asked for found nothing, whether or not the call had worked.

## Why it matters
Such a test fails for no fault, or, asked the other way round, passes with one. Ask the replica or the pump that made the command, in the core's own tests, or read what the server got.
