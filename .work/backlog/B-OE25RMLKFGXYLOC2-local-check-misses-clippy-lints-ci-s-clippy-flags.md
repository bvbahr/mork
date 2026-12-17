---
created: 2026-12-17
---

# B-OE25RMLKFGXYLOC2 local check misses clippy lints CI's clippy flags

## Why
TODO: the need or problem, and who has it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
On integrate-ancestry's branch, local `mise run check` passed while CI's clippy flagged items_after_statements and single_char_pattern in a new unit test (CI run 50135849511). A cached clippy run is suspected, unconfirmed. Cost: a CI round trip per miss.
