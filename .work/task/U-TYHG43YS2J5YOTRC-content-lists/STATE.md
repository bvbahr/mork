---
phase: finalize
parent: U-B532JDNQTHES4YSY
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
Close it once main's CI has passed.

## Evidence
- Criterion 1: a test lists every struct of all 14 content files of the base set, one at a time, its values in the declared order, and each is refused by its path; it fails for a file added later until that is covered. Another does `[80, 4]` for a brick's toughness, and one in the protocol's tests loads such a payload as a client does. Each was seen to fail with the rule taken out.
- Criterion 2: the base set and every compiled set load as before, and a test reads vectors, a tuple and an array through the rule. Every other refusal keeps its words.
- The load grows by 0.6 to 3.6 µs for each of the five largest files (release build, gpc21).
- Check, analysis and the suite (2,295) pass on the branch (gpc21, time not judged); its three tests of the base set take 0.02 s together.
- Reviewed by astra: one medium finding, the case that D-4Y4EBIKXBMFBDA77 asks of a judge outside the protocol's sources, mended and verified (shelf `briefs/content-lists-review-result.md`, `content-lists-verify-result.md`).

## Harvest
- [x] learning: serde's structs take a list for their fields, and what serde buffers is read past the rule. Not recorded: the head of core/src/content/named.rs says both, where a reader needs them.
