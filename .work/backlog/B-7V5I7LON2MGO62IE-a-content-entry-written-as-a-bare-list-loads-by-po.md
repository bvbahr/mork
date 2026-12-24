---
created: 2026-12-24
---

# B-7V5I7LON2MGO62IE A content entry written as a bare list loads by position instead of being refused

## Why
A list where named fields belong is a mistake, and the load takes it: `"toughness": [80, 4]` becomes threshold 80 and durability 4, so a brick nothing in the base game can damage. The type check refuses it in this repo's content. A modder's set that nobody type-checks, or JSON written by hand, gets no such word, so this is worth having before players write sets.

## Done-when
- Both parses of content, the shared files' and the local files', refuse a list where an entry has named fields, and name the entry.
- Values that are lists by design, a colour among them, load as before.

## Notes
- Found by the review of blocks' toughness (slice/bashing, step 1). It is no fault of that field: serde's derived structs take a list for their fields in order, and `deny_unknown_fields` does not stop it.
- The parses are `parse` in core/src/content/shared.rs and `Local::parse` in core/src/content/mod.rs.
