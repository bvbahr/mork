---
date: 2026-12-10
read_if:
  - you upgrade the bytes crate or change how the server holds the content payload
refs:
  - server/src/block.rs#PAYLOAD_OWNER_BYTES
---

# L-6XEUAKARXHQDEIYF The payload owner's budget follows the bytes crate's private record

## Observation
The server block budgets the shared record `Bytes::from_owner` makes as the bytes crate's private owner type, which is not a public contract.

## Why it matters
A bytes upgrade can move it; the block's exact-bytes test catches that, and the fix is the budget, not the test.
