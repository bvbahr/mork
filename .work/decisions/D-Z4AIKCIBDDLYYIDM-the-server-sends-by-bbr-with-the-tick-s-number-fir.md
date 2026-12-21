---
status: accepted
importance: structural
date: 2026-12-21
read_if:
  - changing the server's congestion control or the order of its sends
  - the heard clock advances unevenly on a lossy link
refs:
  - core/src/content/server.rs#tick_first
  - server/src/sim.rs#announce_tick
---

# D-Z4AIKCIBDDLYYIDM The server sends by BBR with the tick's number first

## Context
On a link that loses 2 % each way, zombies, other players and the shown clock moved in jerks: the tick's number and the actors' header went out together, so one lost packet lost both, and the heard clock stood still for a tick.

## Decision
- The tick's number is sent as the tick begins, before its work, and the server's connections use quinn's BBR instead of its default, Cubic. Both are server content; the base turns both on (the owner, bbr-default = bbr-now, 2026-12-17).

## Why
- Only both together removed the gaps in the trials. Sent early, the tick's number no longer shares the header's loss, but under Cubic new gaps came in its place, most likely because the extra packets meet more loss and Cubic's window, a few kilobytes on such a link, then holds datagrams back. BBR alone leaves the shared loss.
- BBR also joins a slow link inside the join's timeout, where Cubic does not.
- The owner saw the difference on the impaired link, and judged looking and walking good there with it (2026-12-21).

## Consequences
- quinn calls its BBR experimental. Where two clients fill one limited link it offers far more than the link carries, and its rare gaps are longer than Cubic's.
- Neither change touches the player's own walk: its corrections come from the input stream (D-NQZOY45L24TQMRQ7).
