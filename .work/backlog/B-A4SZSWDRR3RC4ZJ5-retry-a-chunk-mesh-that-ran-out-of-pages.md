---
created: 2026-12-04
---

# B-A4SZSWDRR3RC4ZJ5 Retry a chunk mesh that ran out of pages

## Why
A chunk whose mesh found no free page keeps an old surface, or none, until it changes again, so a player can see a hole or a stale wall after a burst of meshing. The page count is sized with the view distance, so it is rare, and it is silent apart from the workers' count.

## Notes
A mesh that finds no free page leaves the chunk as it was until it changes (replica complete_mesh); the workers already count the misses. Retry it when pages are freed.
