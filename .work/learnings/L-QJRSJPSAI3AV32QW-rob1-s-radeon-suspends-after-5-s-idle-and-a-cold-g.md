---
date: 2026-12-04
read_if:
  - you measure startup or a first frame on rob1
  - a run on rob1 is seconds slower than expected at its start
refs:
  - tools/harness/src/run/frame_run.rs#FRAME
---

# L-QJRSJPSAI3AV32QW rob1's Radeon suspends after 5 s idle and a cold GL context then takes about 4.2 s

## Observation
The Radeon on rob1 runtime-suspends after about 5 s idle. Creating a GL context on it cold takes about 4.25 s, warm about 0.11 s. The resume is the kernel's: opening the render node alone takes about 4.1 s cold (task/first-frame).

## Why it matters
A launch-to-first-frame mark on rob1 is mostly the GPU waking unless the GPU was just in use.
