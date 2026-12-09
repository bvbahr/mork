---
created: 2026-12-08
---

# B-2A7BOWBMRMBGMAOP Set the per-player downlink budget from a stated target connection, and hold it in a test

## Why
D-CBCY4M2MH23FPM7A's 256 kbit/s down (64 up) in steady play was an estimate when the budgets were set (2026-12-04), never derived from a target connection nor measured against one; the only measurement since is fit's rob1 run, 76 kbit/s to the busiest of 8 walking players. With the datagram ceiling from QUIC (1150 B), a full actors datagram at 30 Hz is about 286 kbit/s (289 with the avatar's 34-byte record), reachable once mobs come near players, and nothing asserts the budget.

## Notes
Owner, 2026-12-08: the 256 is a placeholder; set it from a stated target (e.g. weak home DSL or a mobile hotspot), then a test measures the steady downlink against it and the activity tiers (D-JVZKFAZKHJMQBQBJ) or a per-tick actor cap keep it there. Amend D-CBCY4M2MH23FPM7A when set. Before mobs (B-AKJYSKDQR6PKSYQO).
- Edit bursts are judged against it too: B-JSYFN2YQEJG2PN7A's per-column batching waits on this figure.
