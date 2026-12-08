---
created: 2026-12-08
---

# B-B5CAF5MOADMQS6X2 "Base" names only the base set, the pack list leaves packs/, and a set is called a set

## Why
The base set is "base" everywhere now, but overlay.change(base, …) uses base for whatever set is overlaid, so test.jsonnet has a base that is not base.jsonnet. mork.deadvox.libsonnet sits in packs/ and is named like a pack but is the list of packs, with no id in packs.libsonnet, and tests_support::test_world ("the test content pack's world") loads the test set, the pack plus common.libsonnet. One word for two things is what a modder copies wrong.

## Notes
From the second overarching review of 2026-12-08 (part 3, N16). Name the set one way everywhere; rename the overlay's argument to what it is (any set); move the pack list out of packs/; say test set where a set is meant.
- Owner, overarching-2 sheet (base-name = base): "base" everywhere, as the set's file is named; "shipped" and "the product" go (D-WBK5FRXWG7ZVCJJW). Done by task/naming-calls (58d965f): "shipped" is left only in its other senses.
- Left: overlay.change's `base` argument names any overlaid set (content/lib/overlay.libsonnet); the pack list content/packs/mork.deadvox.libsonnet leaves packs/; tests_support says "the test content pack's world" where the test set is meant (core/src/content/mod.rs, test_world, test_actors).
