---
date: 2026-12-11
read_if:
  - adding a phase or check to the harness's window-ui run
  - window ui's step grows in a suite run
refs:
  - tools/harness/src/run/window_ui.rs#check_forget_and_denied_devtools
---

# L-U66MKZ6KWRNXYS3O A window ui visit's cost is its start and join, so an in-world check rides a visit already in the world

## Observation
A window ui visit costs its server start, client start, join and world shot: about 6.5 s on the build host and 13 s on the measuring host. Key steps taken inside a visit already in the world cost well under a second. Two devtools phases that each started their own visit raised the suite from 136 to 166 s of 151 on the measuring host; riding the trusted and forget visits brought it to 139 s with every check kept (task/review-40-fixes).

## Why it matters
A new in-world check belongs inside an existing visit unless it needs a server the others cannot share; a server's content set can often be chosen so the visits before it, which are refused before they load content, are unaffected.
