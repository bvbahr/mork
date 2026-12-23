---
created: 2026-12-23
---

# B-4VIQTAJA7NHTLEGX A prune can delete a cache entry that another placing has just replaced

## Why
The content cache's prune picks the oldest entries by one scan and removes each by its path. If another placing renames a fresh file onto that path in between, the prune deletes the fresh one: the placing has said it succeeded, and the load after it finds no entry. The review of task/cache-races found it (briefs/cache-races-review-result.md on the shelf, medium). It is older than that task and nobody has seen it happen.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- core/src/content/cache.rs, `prune` and `place`. It takes two placings at once, one of them of an entry that is among the oldest.
- The reviewer's remedy: replacing and removing take one lock across processes, and the entry is looked at again under it.
- What it costs a player is one failed join; the next fetches the content again (not tried).
