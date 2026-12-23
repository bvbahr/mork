---
created: 2026-12-23
---

# B-RHQZW6FFFBG55TF7 Figures the uplink's measurement left unexplained

## Why
The runs that set the steady uplink's measure (task/steady-uplink, 2026-12-23) left four things nobody has explained:
- a join sends 176 to 606 kbit/s, though a client mostly receives while it joins;
- on gpc21 `join_to_playable` comes near its limit;
- in 2 of 8 players trials walkers were not in their places when the window opened;
- a full desk tick is either about 2 or about 9.6 ms, with little between.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- tools/harness/trials.json
- server/tests/support/world.rs
