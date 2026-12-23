---
date: 2026-12-11
read_if:
  - comparing a client system's thread CPU with a bench
  - a main-thread system costs several times its bench on the reference machine
refs:
  - server/tests/world.rs
---

# L-G7PS3MIVRPPJ5CTQ On powersave a main-thread system's CPU is read at the governor's floor clock

## Observation
On the reference machine's powersave governor, which its measured runs used until 2026-12-23, the client's main thread waits for the GPU over half of each frame, so the core idles to its 800 MHz floor before the next frame's systems run. actors-pump then costs 4.7 times its back-to-back bench; a bench that idles 5 ms before each pump matches the client to about 1 % at 128, 192 and 256 actors (task/pump-worst, 2026-12-11). The work is the same cycles; the clock differs.

## Why it matters
A bench run back to back reads a boosted clock and flatters a main-thread system. Set a bench beside a frame run at a pace with idle between iterations, and treat any cut in cycles as counting in full at the floor clock, where budgets are judged (L-B4FDU6J4UGHQGRBS).
