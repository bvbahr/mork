---
created: 2026-12-08
---

# B-B5CAF5MOADMQS6X2 One name for the base content set, and the pack list out of packs/

## Why
The base set (content/sets/base.jsonnet) was "shipped" in every script and Rust helper (shipped(), content_dir base), and "the product" in content/packs/mork.deadvox.libsonnet. overlay.change(base, …) uses base for whatever set is overlaid, so test.jsonnet has a base that is not base.jsonnet. mork.deadvox.libsonnet sits in packs/ and is named like a pack but is the list of packs, with no id in packs.libsonnet, and tests_support::test_world ("the test pack's world") loads the test set, the pack plus common.libsonnet. Three words for one thing and one word for two.

## Notes
From the second overarching review of 2026-12-08 (part 3, N16). Name the set one way everywhere; rename the overlay's argument to what it is (any set); move the pack list out of packs/; say test set where a set is meant.
- Owner, overarching-2 sheet (base-name = base): "base" everywhere, as the set's file is named; "shipped" and "the product" go. "The product" names a real game, as skelly defines it (the thing not published on GitHub), so it never names the base set (D-WBK5FRXWG7ZVCJJW). The naming coder does it next, with the pack words (B-TGJ3WLXDKC3CF33B), the pump's checks and the sim's reach (task/naming-calls U-VRQ5WAI6APVLYGPS); the overlay's argument, the pack list's place and the test set may come with it or stay here.
