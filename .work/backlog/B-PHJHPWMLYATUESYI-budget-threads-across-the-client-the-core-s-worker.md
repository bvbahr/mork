---
created: 2026-12-08
---

# B-PHJHPWMLYATUESYI Budget threads across the client, the core's workers and the single-player server

## Why
D-WAITJHUJJGGWCIPM has threads budgeted in config across the client main thread, audio, core workers and the single-player server's process, so single-player on a 4-core machine does not oversubscribe. Today client.json and server.json each set their own thread counts (net_threads, worker_threads; threads, generation_threads) and nothing sums them against the machine; single-player, which runs both, is who meets it.

## Notes
From the whole-picture review F20. Lands with single-player (D-B55FU43Y54ZJ5EEM), or earlier if a measured run shows the two processes competing.
