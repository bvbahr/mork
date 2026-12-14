---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you add a test of client C code that needs no display or server
  - you add a C test binary or a suite step for one
refs:
  - client/src/unit_test.h
  - client/src/test_check.c
  - scripts/unit-test.sh
  - scripts/build.sh
---

# D-32IIESG6VPTXJMW3 Display-free client C logic is tested in the one unit-test binary

## Context
The display stamp's line (client/src/display_line.c) needed a test without a display, and a second subject, the dig rest (B-QGG6NUZHNX646FLX), was queued. Each could have grown its own binary and runner.

## Decision
Client C logic that needs no display or server is tested in one binary, `unit-test`: each subject is a checks function declared in client/src/unit_test.h, its sources listed once in scripts/build.sh (unit_tested_sources) and linked into both unit-test and the client that ships them. ui-test stays the UI host's. Both count their checks through one helper, client/src/test_check.c, and print one summary form.

## Why
One way per thing: a binary and runner per subject would multiply build lines, suite steps and copies of the check counter. Compiling each tested source once and linking it into both keeps the tested code the shipped code.

## Consequences
- A new subject is a checks file and a list entry, not a new step (scripts/unit-test.sh runs every variant's binary).
- The windows variant builds unit-test but the suite runs it only under MORK_WINE, as ui-test.
