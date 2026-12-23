---
date: 2026-12-23
read_if:
  - you make a folder that something else may remove at the same time
refs:
  - core/src/content/cache.rs
---

# L-HDMOBB5FWFTPB3UL std's create_dir_all can answer File exists for a folder that is gone

## Observation
`create_dir_all` tries mkdir, and when that says the folder exists it looks whether it is one. A prune that removes the empty folder between the two leaves nothing to find, so the call answers File exists for a folder that is gone. The content cache took that for a cache it could not write: 2 of 200 runs under a full suite's load.

## Why it matters
Only a removal beside it shows it, so it looks like a fault of a loaded host. Code that makes a folder others may remove tries again a bounded number of times, and reports the folder as unwritable only after that.
