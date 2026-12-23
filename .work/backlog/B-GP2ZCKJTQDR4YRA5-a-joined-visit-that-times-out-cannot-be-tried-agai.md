---
created: 2026-12-23
---

# B-GP2ZCKJTQDR4YRA5 A joined visit that times out cannot be tried again, and the wait before the join is still bounded as a whole

## Why
A player whose server goes silent while the view loads has to restart the client, and the seat stays taken until the server notices. And a slow link that needs longer than the limit to fetch the content never joins at all, though it makes progress.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- client/src/visit.c holds the limit; after the join it is on the time without a chunk (U-DHSBYMWVIA7JRYLM).
