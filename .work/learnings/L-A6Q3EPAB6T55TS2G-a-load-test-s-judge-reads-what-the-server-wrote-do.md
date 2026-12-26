---
date: 2026-12-26
read_if:
  - you add a phase or a judge to a load scenario
  - a load run passes and you doubt that it exercised what it names
refs:
  - server/src/stages.rs#HerdCounts
  - server/tests/support/world/hordes.rs#judge_try_kind
---

# L-A6Q3EPAB6T55TS2G A load test's judge reads what the server wrote down on each tick, and states how much of it there must be

## Observation
The first judges of the hordes' load test worked their facts out from outside: whether a tick had tried, whether a word was lost on the link, on which tick a place in the table came free, how full the table was. Two reviews found thirteen ways for a wrong run to pass, seven of them of this kind, and some for a sound run to fail. A tick number the server had skipped read as a lost message. A test client with no room for actors showed what it was told and never what it would draw. A loop bounded by the ticks it had kept went on for ever when the log came back empty.

Once the server wrote down on each tick what it had tried, read, placed and refused, and the judges read that, they held.

## Why it matters
A load test that passes for the wrong reason guards nothing, and nobody looks at it again. So have the server record the fact on the tick it happens, let the judge read it, and state how much of it there must be: how many ticks of each kind, how full, over how long. Bound each loop by what went past, not by what was kept.
