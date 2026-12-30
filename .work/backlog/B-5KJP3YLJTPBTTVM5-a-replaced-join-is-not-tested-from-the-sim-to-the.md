---
created: 2026-12-29
---

# B-5KJP3YLJTPBTTVM5 A replaced join is not tested from the sim to the close

## Why
Of two joins of one player that wait at once the older is ended as replaced. The sim's part and the client's part have tests of their own, but no test covers the lines of server/src/session.rs#join between them: the log line and the close. A scenario of two real clients did (8bb615711), and was taken out, since a host that stalls for over a second between the two asks lets the older in first and fails it. Two smaller faults of tests came up beside it. In core/src/net/client/stall_tests.rs, a_join_replaced_behind_its_welcome_ends_replaced_and_is_never_connected takes any datagram sent after the welcome for the close, so a retransmission at that moment fails it. In server/src/sim/leaving.rs, the_desk_is_refused_as_held's content has an outbox of 64, which a server refuses (136 to 4096).

## Done-when
- A test in the server's library drives a session's join over a real connection against a sim it steps by hand, and shows the replaced join's close and its log line, with no wall time deciding the order
- The buffered welcome's test waits for the close itself, not for a count of datagrams
- Every test in leaving.rs runs on content a server would start on

## Notes
TODO
