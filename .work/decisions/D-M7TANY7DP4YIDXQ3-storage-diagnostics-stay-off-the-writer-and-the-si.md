---
status: accepted
date: 2026-12-13
read_if:
  - you report storage or writer failures
  - you add output to the server's stop path
refs:
  - server/src/storage/writer.rs#diagnostics
  - server/src/storage/writer.rs#supervise
  - server/src/stats.rs#published
---

# D-M7TANY7DP4YIDXQ3 Storage diagnostics stay off the writer and the sim, as a latest detail plus a count, and terminal reporting is supervised

## Context
A storage failure must reach the operator as a plain message with the detail in the log (D-WKXBE4UQWRSC7MZS, which this refines for the writer), but stderr may be a pipe nobody reads, and the writer and the sim must stay inside their deadlines.

## Decision
Neither the writer nor the sim writes diagnostics. A separate reporter prints the latest pending failure detail, and the server's counters count every failure. Terminal failure reporting stays under the same supervision that forces an exit.

## Why
Output that blocks inside the writer would hold back the result of a failed publication, hiding the failure and spending the window its one retry needs; inside the sim it would stall play. An unbounded queue of errors would break the frozen block, while only the latest detail is actionable and the count keeps the tally honest. Without supervision, a full stderr pipe could hold a failing server open while it tries to say why.

## Consequences
An operator may miss intermediate failure details but never the count or the last one.
