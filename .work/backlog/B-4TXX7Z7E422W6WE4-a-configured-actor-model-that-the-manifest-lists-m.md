---
created: 2026-12-09
priority: '3'
---

# B-4TXX7Z7E422W6WE4 A configured actor model that the manifest lists more than once is refused

## Why
Manifest::resolve (core/src/actors/manifest.rs) takes the first mob and the first doll with the model's id, so which of two entries is drawn, or whether the model resolves at all when the id recurs in another pack, depends on manifest order. D-KRHM3ETE3FE6CWUA makes an ambiguous model an error. The pinned release has no duplicate today.

## Notes
Settle what identifies a model first: pack and id, as manifest.rs#doll_files and tools/fixtures/reference.mjs match it, or id alone, as resolve does. Then refuse more than one candidate, with a test that reversing the entries changes nothing. Matching on pack changes the "is in asset pack q of the release, not in p" refusal and its test. From overarching review 21.
