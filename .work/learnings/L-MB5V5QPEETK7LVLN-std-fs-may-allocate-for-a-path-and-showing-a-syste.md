---
date: 2026-12-23
read_if:
  - you read, write or name a file, or report a system error, in code that runs in play
refs:
  - core/src/publication.rs#Publication
---

# L-MB5V5QPEETK7LVLN std::fs may allocate for a path, and showing a system io::Error always does

## Observation
`std::fs` builds a native name for each call, on the heap for every Windows path and for long Unix ones. `Display` of an `io::Error` that holds a system code makes a `String` for the system's words. Eight allocations a save of the view settings came from these two and the draft's name.

## Why it matters
Code that runs in play may not use the heap (D-PSG42SGCEEZ762OS). It needs its file's name prepared at the start and its own words for a system error; core/src/publication.rs has both.
