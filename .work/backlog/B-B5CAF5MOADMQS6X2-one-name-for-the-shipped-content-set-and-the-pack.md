---
created: 2026-12-08
---

# B-B5CAF5MOADMQS6X2 "Base" names only the base set, the pack list leaves packs/, and a set is called a set

## Why
The base set is "base" everywhere now, but overlay.change(base, …) uses base for whatever set is overlaid, so test.content.ts has a base that is not base.content.ts. mork.deadvox.ts sits in packs/ and is named like a pack but is the list of packs, with no id in packs.ts, and the core's test helper `test_shared` ("the test content pack's shared content") loads the test set, the pack plus common.ts. One word for two things is what a modder copies wrong.

## Notes
From the second overarching review of 2026-12-08 (part 3, N16). Name the set one way everywhere; rename the overlay's argument to what it is (any set); move the pack list out of packs/; say test set where a set is meant.
- Owner, overarching-2 sheet (base-name = base): "base" everywhere, as the set's file is named; "shipped" and "the product" go (D-WBK5FRXWG7ZVCJJW). Done by task/naming-calls (58d965f): "shipped" is left only in its other senses.
- Left: overlay.change's `base` argument names any overlaid set (content/lib/overlay.ts#change); the pack list content/packs/mork.deadvox.ts leaves packs/; the tests_support helpers `test_shared`, `test_habitus` and `test_block` say "the test content pack's …" where the test set is meant (core/src/content/mod.rs#tests_support).
