---
created: 2026-12-08
---

# B-KJRQ33AI66YYJGGH The content compiler refuses a number JSON cannot carry exactly

## Why
D-4YGMDV6C6WHJW46H says an integer past 2^53 is carried as a string or refused, since JSON readers round it, but nothing does either: tools/content (lib.rs) manifests whatever the evaluator yields. terrain_seed is a u64 (core/src/content/server.rs), so a seed past 2^53 written in Jsonnet compiles to a rounded value that still loads, another world than the one written.

## Notes
From the second overarching review of 2026-12-08 (part 1, code against record). Have the compiler refuse a manifested number that is not exactly representable, with a test, or carry such fields as strings.
