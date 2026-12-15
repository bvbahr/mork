---
created: 2026-12-15
---

# B-FZ3ALO633WH4CFJP An out-of-game admin channel on the server's host, starting with setting the time of day

## Why
Nothing can change a running server from outside it. The operator's only means are the start flags, the stopped-server character commands, and stopping it. A playtest that needs a time of day waits out the clock (a game day is 3 real hours), or else a fresh world has to be started from a fixture set such as demo-zombie-night.

The owner asked for this to be kept as an idea (2026-12-15): an out-of-game admin channel on the server, reachable only from its host (a Unix socket or stdin). It would hand commands such as "set the time of day" to the sim through the desk (`server/src/desk.rs`), so that the lead or the operator can steer a live demo. An in-game admin tool for granted players is a different thing: it is task 4 of slice devtools.

## Done-when
- An operator on the server's host can set the time of day on a running server, and every joined client sees the change.
- Nothing off the host can reach the channel.
- Each command and its outcome is logged.

## Notes
TODO
