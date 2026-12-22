---
created: 2026-12-23
---

# B-4LROXWXC3EKYCXGU The downlink's judged rates round down, so a breach under one kbit/s passes

## Why
Kbit::of (server/tests/support/mod.rs, every .busiest figure) and the players trial's steady_kbit both drop the fraction, so 500.9 kbit/s reads 500 and holds. The uplink had the same fault and is judged rounded up since task/steady-uplink.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
Found by that task's fix round. Use one exact comparison for both directions: compare bytes and spans, round only what is printed.
