---
created: 2026-12-10
---

# B-7LYG4K56XVKTE2EC The content cache's notes and the fetch's verification parse go untold on the net thread

## Why
core/src/net/client.rs#fetch drops the CacheNotes from a join's lookup or placing, and the fetch's verification parse has no timing of its own, because the net thread has no log. Carrying the notes and a timing mark to the API thread would put both in the client's log and give the third parse its number.

## Notes
From task/content-fetch's harvest (two items merged).
