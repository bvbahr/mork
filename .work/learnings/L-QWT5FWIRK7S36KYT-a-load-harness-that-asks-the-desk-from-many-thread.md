---
date: 2026-12-26
read_if:
  - you add load or edits to the world scenario
  - a tick is slow in the load scenario only
refs:
  - server/src/stages.rs#Laps
---

# L-QWT5FWIRK7S36KYT A load harness that asks the desk from many threads takes milliseconds from the tick it measures

## Observation
A load run that asked the server's desk for its edits from one thread each took 3 ms from the sim's tick on the reference machine (four cores) without one edit being made: idle askers cost 9.0 ms against 6.0. A stage timed by the wall clock read up to 1.8 times its CPU while those threads kept putting the sim off its core.

## Why it matters
A harness on the server's own machine is part of what it measures. Ask from few threads, time stages by the thread's CPU, and run the harness idle once to see what it takes, before a slow tick is blamed on the server.
