---
created: 2026-12-23
---

# B-SVMG73J5FYN2PMYR A client can send builds it has no room to predict, so what it can owe has no declared limit

## Why
The server's input queue has room for the builds a client can predict at once (`MAX_PREDICTED_BUILDS`). The client also sends a build its table of predictions cannot track, so over a held link it can owe more than the queue was sized for, and those are refused.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Found by task/overdue-builds (U-77S5QU2GUDOFMO7C). Refused ones are counted (`builds_refused`), so a playtest shows whether this happens.
- Either the client holds back a build it cannot predict, or the limit on what it sends is declared and the queue sized from it.
