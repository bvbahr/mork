---
created: 2026-12-08
---

# B-2A7BOWBMRMBGMAOP Set the per-player downlink budget from a stated target connection, and hold it in a test

## Why
D-CBCY4M2MH23FPM7A's 256 kbit/s down (64 up) in steady play was an estimate when the budgets were set (2026-12-04), never derived from a target connection. The world scenario checks the 256 placeholder at reduced view, leaving both the target connection and steady play at full view open. With the datagram ceiling from QUIC (1150 B), a full actors datagram at 30 Hz (`MAX_ACTORS` of `ACTOR_BYTES` records, core/src/protocol.rs) exceeds 256, reachable once mobs come near players, and no test holds that load to a target.

## Notes
Perf: measure steady per-player downlink at 128/48 m for eight players. U-25AUAKLX5ZM3LGZ3 measured 40/24 m only: seven walking or standing at 142 or 132 kbit/s, eight standing at 151. Full-view viewer burst does not establish steady downlink. For uplink see B-ZE4HUINVRC2FSWMX.

Owner, 2026-12-08: the 256 is a placeholder; set it from a stated target (e.g. weak home DSL or a mobile hotspot), then a test measures the steady downlink against it and the activity tiers (D-JVZKFAZKHJMQBQBJ) or a per-tick actor cap keep it there. Amend D-CBCY4M2MH23FPM7A when set. Before mobs (B-AKJYSKDQR6PKSYQO).
- Edit bursts are judged against it too: B-JSYFN2YQEJG2PN7A's per-column batching waits on this figure.
- Asked on sheet /opt/coding/share/mork/drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json (2026-12-13).
- Owner, 2026-12-13 (link-1m): the target is a 1 Mbit/s connection, half for the game: steady downlink 500 kbit/s per player, replacing the 256 placeholder of D-CBCY4M2MH23FPM7A (amend at the item's start). It also sets the pending limit on edit bursts. Uplink stays 64 (B-ZE4HUINVRC2FSWMX).
