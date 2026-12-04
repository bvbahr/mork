---
created: 2026-12-04
---

# B-KW4EBVR2F5X5OMTY World::tick's wire buffer allocates every few ticks

## Why
TODO: the need or problem, and who has it.

## Notes
perf. Found by the instruments task's allocation test: split plus put_i32_le reserve about every 5 ticks. Goes with the server's outboxes (B-MUUEVTDCI6YLCOR6), which give each client a fixed buffer.
- Narrowed by the reshape: the sim and generation threads allocate nothing; the tick's wire buffer is now a Bytes::copy_from_slice per datagram on the network runtime.
