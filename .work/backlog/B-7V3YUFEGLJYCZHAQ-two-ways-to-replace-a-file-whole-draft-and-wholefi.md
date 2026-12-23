---
created: 2026-12-23
---

# B-7V3YUFEGLJYCZHAQ Two ways to replace a file whole: Draft, and WholeFile without the heap

## Why
`core/src/draft.rs` and `WholeFile` in `core/src/publication.rs` promise the same thing, so a mend to one can miss the other, as the retry of a cut open would have.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Move `core/src/net/trust.rs` and Draft's other callers to `WholeFile` where their path fits its bound, or build one on the other.
