---
created: 2026-12-17
needs: owner
---

# B-BBB26RYES4MQHNOY Joining one's own server never asks to trust its key

## Why
The owner presses "Trust" at every `mise run run`: play starts its server on a random loopback port (`tools/harness/src/run/play.rs`, `listen: "127.0.0.1:0"`) and the client pins a key per address (`core/src/folders.rs`), so each run is a new address. A player's own server, started by their own client or harness, should be trusted without asking; single-player runs the server as a child on loopback (D-B55FU43Y54ZJ5EEM).

## Done-when
- `mise run run` asks once at most, or never, for the server its own harness started
- A server the player did not start still asks, and a changed key at a pinned address is still refused

## Notes
- The owner works on it from the agent2 session (2026-12-17); plan on the shelf, handoff/2026-12-17-agent2-plan.md
