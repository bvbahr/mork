---
created: 2026-12-23
---

# B-D7OAZXGAZPYV6UDR A digest that comes late makes a chunk current again though a newer edit of it was heard

## Why
Prediction then walks on a block the client has been told is gone, until the next digest or the chunk sent whole.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Hold a chunk at 1, hear a digest of 4, let the install of 4 fail, then get a delayed digest of 1: `reconcile` in core/src/replica.rs finds the held version equal to the server's word and clears `needs_full`. A failed install forgets the server's word, so nothing says that 4 was ever told.
- It takes a failed install and a reordered digest in one chunk. Main did this before task/late-edit (seen on main at d1b0bcac).
- Found by the verification of task/late-edit (2026-12-23, briefs/late-edit-verify-result.md on the shelf), rated high there.
