---
status: accepted
importance: structural
date: 2026-12-17
read_if:
  - a second session wants to push main
  - integrate refuses because origin's main moved
refs:
  - scripts/integrate.sh
---

# D-KA5BQEXW4ECSEZCJ Only the lead merges to main; a second session works on branches

## Context
The drive's integrate stopped after the owner's second session pushed a records commit to main between integrate's push and its log. Teaching integrate to take such commits in took three review rounds, and each round found narrower races in the same code.

## Decision
Only the lead session merges to main. A second session works on branches, and the lead integrates them like any other branch. integrate keeps refusing when origin's main moved under it, because nothing else should move it.

## Why
It is the owner's call (integrate-shared-main sheet, 2026-12-17). One writer to main removes the race at its source, at no cost to the harness. The adoption code (branch worktree-agent-a635b7eb655ea6e48, 9159e6c1) is scrapped.

## Consequences
A second session's work reaches main only through the lead's review and gate, so it waits on the lead's turn. integrate needs no handling for another writer. A push to main from anywhere else is now a fault to report, not a case to absorb.
