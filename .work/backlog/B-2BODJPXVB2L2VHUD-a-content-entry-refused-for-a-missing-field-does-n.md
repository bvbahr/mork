---
created: 2026-12-26
---

# B-2BODJPXVB2L2VHUD A content entry refused for a missing field does not say which entry it is

## Why
An entry that lacks a field is refused with the field's name and not its own (`core/src/content/named.rs` hands on what the parser says). Whoever writes a pack with many kinds has to search all of them for the one that is meant.

## Done-when
- The refusal names the pack, the entry and the field

## Notes
- Matters once others write packs (milestone/moddable).
