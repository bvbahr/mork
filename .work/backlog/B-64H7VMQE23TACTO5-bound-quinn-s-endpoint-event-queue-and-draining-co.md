---
created: 2026-12-12
---

# B-64H7VMQE23TACTO5 Measure Quinn's endpoint event queue and draining connections (revisit bound if growth shows)

## Why
Perf. Quinn 0.11.12 queues endpoint-to-connection events on an unbounded channel before flow control, so its public settings cannot enforce a hard network heap ceiling. Closed connections can also retain transport state after their serving tasks release their places.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Ruling (2026-12-13, `defer-measure`, sheet `drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json` on the mork shelf): keep Quinn as it is and measure its memory use; revisit patching or replacing the channel only if measurements show unacceptable growth.
- Account for draining connections as well as active tasks. The queue is in Quinn 0.11.12, `quinn/src/endpoint.rs:614,827`. Keep any future enforced bound apart from the network-worker peak regression check, and attribute the queue's bytes without the allocation-by-owner instrument (B-HFQL4VYHNZAJF3MU, not pursued).
- Deferred pending the owner (2026-12-15 backlog cull): the owner asked on 2026-12-13 to measure before deciding whether to change the transport; the game-first direction stops new measurement work, so the owner says whether that instruction stands.
- Owner's question (2026-12-15, no option chosen, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): "what are the main feasible options?" The options are on drive-calls/2026-12-16-followups (bl-64h7-quinn); whether and when to measure stays pending the owner.
