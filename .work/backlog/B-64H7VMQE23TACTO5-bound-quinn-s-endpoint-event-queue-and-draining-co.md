---
created: 2026-12-12
---

# B-64H7VMQE23TACTO5 Bound Quinn's endpoint event queue and draining connections

## Why
Perf. Quinn 0.11.12 queues endpoint-to-connection events on an unbounded channel before flow control, so its public settings cannot enforce a hard network heap ceiling. Closed connections can also retain transport state after their serving tasks release their places.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
The owner decides whether to patch or replace the channel, or change transport. Account for draining connections as well as active tasks. The queue is in Quinn 0.11.12, `quinn/src/endpoint.rs:614,827`. Keep an enforced bound apart from the network-worker peak regression check, and coordinate attribution with B-HFQL4VYHNZAJF3MU.
- Asked on sheet /opt/coding/share/mork/drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json (2026-12-13).
- Owner, 2026-12-13 (defer-measure): keep Quinn as it is and measure its memory use; revisit a patch only if measurements show unacceptable growth.
