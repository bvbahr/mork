---
created: 2026-12-23
---

# B-LZOJW5SOH5VWNBVR A repair and an edit compare the folded hash even where the whole one came

## Why
Generated chunks are held to the server's whole 64-bit hash since U-MUDT4AW6C2UBAVOI. The jobs that apply edits, and the reconcile, still compare 32 bits, also where an answer or a digest brought all 64.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- The sections of edits carry only the fold on the wire, so those stay as they are.
- What it costs is a wrong chunk kept in one of 2^32 differing hashes. Low.
- core/src/replica.rs, core/src/workers.rs.
