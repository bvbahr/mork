---
phase: execute
parent: U-X66PFEM7EX3253ZX
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - Both parses of content, the shared files' and the local files', refuse a list where an entry has named fields, and name the entry.
  - Values that are lists by design, a colour among them, load as before.
---

# task/content-lists

## Purpose
A list where named fields belong is a mistake, and the load takes it: `"toughness": [80, 4]` becomes threshold 80 and durability 4, so a brick nothing in the base game can damage. The type check refuses it in this repo's content; a modder's set that nobody type-checks, or JSON written by hand, gets no such word.

## Scope
In: the two parses, `parse` in core/src/content/shared.rs and `Local::parse` in core/src/content/mod.rs, for every entry of every content file.
Out: any other rule on content, and how other errors read.

## Context & constraints
- The review of blocks' toughness (slice/bashing, step 1) found it. It is no fault of that field: serde's derived structs take a list for their fields in order, and `deny_unknown_fields` does not stop it.
- It holds for every entry, those added later too, without a word at each type. So it belongs in the parse and not in the types.
- It goes to main by itself; the waiting branches of slice/bashing touch core/src/content/shared.rs only lightly.

## Next
A coder builds it on task/content-lists (brief: shelf `briefs/content-lists.md`); then its review.

## Evidence

## Harvest
