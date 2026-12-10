---
date: 2026-12-10
read_if:
  - a shader stage's source grows past 4 KB in C
refs:
  - client/src/carried.c
---

# L-PUAT6VHBCEQXUASW A C string literal past 4095 bytes is outside C99's minimum, so a long shader stage is joined from parts at init

## Observation
-Woverlength-strings refuses a literal over C99's 4095-byte minimum; the carried lights' fragment stage outgrew it.

## Why it matters
A stage that grows past it is joined from parts into a static buffer at init (carried_shader), not split by hand at each change.
