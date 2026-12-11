---
date: 2026-12-11
read_if:
  - adding diagnostics or counters around a timed client scope
refs:
  - server/tests/world.rs
---

# L-EIHWGC6R7GBEUADI Main-thread work just before a timed system raises the clock it runs at

## Observation
In task/pump-worst a diagnostic that read /proc or sysfs just before actors-pump's timed scope halved the pump's time: the reads woke the core above its floor clock before the pump started.

## Why it matters
A probe placed before a timed scope changes what it measures. Read counters around a timed scope after it, never before.
