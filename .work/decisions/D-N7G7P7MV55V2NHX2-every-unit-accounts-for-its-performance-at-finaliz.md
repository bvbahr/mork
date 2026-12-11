---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you finalize or close any unit
  - you harvest a unit or review a parent's children
  - you set or change a performance budget
refs:
  - AGENTS.md
---

# D-N7G7P7MV55V2NHX2 Every unit accounts for its performance at finalize, and every gap ends somewhere durable

## Context
mork must hold its frame, tick and bandwidth budgets on modest hardware for its whole life. Performance debt grows quietly: each change costs a little, nobody measures what it did not touch, and the sum shows up late, when it is expensive to unpick. A unit's STATE.md is deleted at close, so whatever it knew about performance is lost unless it is put somewhere that lasts.

## Decision
- Every unit's Harvest carries a `perf:` line that says what performance work was done, what was not done, and the gaps left.
- Each gap is fixed before close, becomes a backlog item marked as performance work, or is accepted by a decision that says why.
- A unit with no performance surface says so in one line, with the reason.
- A parent reviews its children's performance backlog at its own finalize, so gaps are judged together and not only one by one.
- The closing commit carries the summary, so history keeps it after the unit's documents are gone.
- A breach or regression found after a unit closed, and confirmed by a second valid run on the same commit against the same references, is a performance backlog item the lead files, naming the commit or range; the breach's first run stays recorded as failed meanwhile (D-XZPKTZAKR3B25SHE), in the measured scenarios' results store.
- A unit claiming a performance effect evidences it with the smallest existing measured run that answers it (AGENTS.md).

## Why
- The owner asked that performance issues never accumulate unnoticed; every item is weighed for whether to go back and revise.
- Asking each unit at finalize costs a line. Finding the same debt by profiling a finished game costs a rewrite.
- A gap stated only in a deleted STATE.md is a gap forgotten. A backlog item or a decision is where the next reader looks.
- Gaps judged in aggregate show trends, such as several small costs on one path, that no single unit sees.
- "Gap" means a miss against a stated budget. Until the game's budgets are recorded (D-CBCY4M2MH23FPM7A, on the reference machine, D-RU5OXNOXJ2EKDEIZ), a gap is stated against the measured numbers and the hardware they came from.

## Consequences
- dev-proc cannot yet enforce the line: close only checks that harvest items are ticked. Until it can, AGENTS.md states the rule and reviewers check it.
- The open spikes follow the rule at their finalize.
- Game budgets (client frame, server tick, memory, bandwidth per player, startup) are recorded on the reference machine (D-RU5OXNOXJ2EKDEIZ), as the floor hardware.
