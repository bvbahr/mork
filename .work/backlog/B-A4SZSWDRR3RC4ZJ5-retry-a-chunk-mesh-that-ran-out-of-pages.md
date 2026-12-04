---
created: 2026-12-04
---

# B-A4SZSWDRR3RC4ZJ5 Retry a chunk mesh that ran out of pages

## Why
TODO: the need or problem, and who has it.

## Notes
A mesh that finds no free page leaves the chunk undrawn until a neighbour changes (replica complete_mesh). Retry it when pages are freed, and count the misses.
