---
date: 2026-12-08
read_if:
  - you commit part of a working tree that also holds staged moves or deletions
  - a dev-proc command staged a deletion for you (drop, close, record --supersedes)
refs:
---

# L-UZHQIKQK6UTE2KH4 git commit without paths commits everything staged, an earlier git mv included

## Observation
A commit meant for a few edited files also carried a rename staged earlier with git mv, because git commit with no paths takes the whole index; dev-proc's drop, close and record --supersedes stage deletions the same way.

## Why it matters
Before a commit meant to be narrow, read git diff --cached --stat, or name the paths; a move landing in the wrong commit breaks the rule that docs and code change in one commit and muddles the trailers.
