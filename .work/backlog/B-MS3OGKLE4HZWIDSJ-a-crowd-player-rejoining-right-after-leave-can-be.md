---
created: 2026-12-14
priority: '1'
---

# B-MS3OGKLE4HZWIDSJ A crowd player rejoining right after leave can be declined, failing world::crowd

## Why
A suite run on the build host failed `world::crowd` with `player 5 did not join: Declined`, right after `crowd.leave()` (`server/tests/support/world.rs#join`, the panic at "did not join"). The rerun passed. It was seen once, on predict-walk's task 3 fix pass on 2026-12-14, a branch that does not touch the seat code.

Most likely the server still holds the leaving player's seat when the rejoin's Hello arrives, so the seat count is full or the name is taken. A test that passes on rerun teaches rerunning reds, and the same race would decline a real player who reconnects at once.

## Done-when
- The cause is named: where a seat outlives its player's leave, with a test that fails on it.
- Either a rejoin right after a leave is admitted by construction, or the test waits for the seat's release. Which one is the server's contract, so say why.

## Notes
- notes Seen again 2026-12-14 on task/suite-headroom: scenarios::keys::a_full_table_gives_a_new_player_the_place_of_one_who_came_and_went_but_not_of_one_who_stayed declined with Decline::ServerFull right after a leave (server/tests/scenarios/keys.rs, the staying.enter after stranger.join). The client maps CONNECTION_REFUSED to ServerFull (core/src/net/client.rs); the server ends the session after lane.leave (server/src/session.rs#serve_session).
