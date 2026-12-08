---
created: 2026-12-08
---

# B-B5CAF5MOADMQS6X2 One name for the shipped content set, and the pack list out of packs/

## Why
The shipped set is base (content/sets/base.jsonnet), "shipped" in every script and Rust helper (shipped(), content_dir base), and "the product" in content/packs/mork.deadvox.libsonnet. overlay.change(base, …) uses base for whatever set is overlaid, so test.jsonnet has a base that is not base.jsonnet. mork.deadvox.libsonnet sits in packs/ and is named like a pack but is the list of packs, with no id in packs.libsonnet, and tests_support::test_world ("the test pack's world") loads the test set, the pack plus common.libsonnet. Three words for one thing and one word for two.

## Notes
From the second overarching review of 2026-12-08 (part 3, N16). Name the set one way everywhere (owner call: base-name); rename the overlay's argument to what it is (any set); move the pack list out of packs/; say test set where a set is meant.
