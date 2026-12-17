---
created: 2026-12-17
---

# B-G6H7XPDHTS4SY5XQ probe_retry test counts a refusal after the client already saw it

## Why
TODO: the need or problem, and who has it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
2026-12-17, suite-measure of 84cebed8 on the measuring host: `net::client::tests::probe_retry_does_not_apply_to_another_address` failed at core/src/net/client.rs:2460 ("different address must not retry CONNECTION_REFUSED"), in 0.15 s, with nothing of the change near it. Server B calls `pending.refuse()` and only then `refusals_b.fetch_add`, so the client can see Declined and read the counter before it is incremented: the assert reads 0 by a race, not a retry. Count before refusing (or wait for the count) and the test reads what it means. The owner's agent2 session works in this file (own-server trust); hand it there or take it after.
