---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - you change connection admission, player capacity or the join gate
  - you interpret the server's network heap measurements or change transport limits
refs:
  - server/src/server.rs#accept_sessions
  - server/src/server.rs#Active
  - server/src/session.rs#serve_session
  - core/src/net/tls.rs#server_config
  - server/tests/allocation.rs#a_session_ended_while_an_answer_waits_to_be_sent_leaves_the_answer_buffer_to_the_next
  - test-support/src/lib.rs#group_peak_bytes
---

# D-LXIQ4QTCORFCS2HI Connection capacity bounds serving tasks; the network peak is a regression check

## Context
A connection consumes transport resources before it earns a seat and can retain them after giving the seat back. The join gate alone cannot bound that population. Quinn's public settings constrain transport credit but not every allocation outside the server block (D-NQZOY45L24TQMRQ7).

## Decision
Player capacity bounds active serving tasks from before handshake until just before the session closes its connection (D-76SZGSFVJWX72H5A), independently of the join gate and occupied seats. A refusal before authentication conveys neither player identity nor seat detail. The network-worker high water is a regression check, not a runtime quota or a quiescent-live assertion.

## Why
Waiting for authentication or seat admission would leave earlier work outside the limit. Waiting for the join gate in the listener would prevent it from refusing excess attempts. A peak catches transient growth that a final live reading misses, without depending on the order of Quinn's frees.

## Consequences
A fetching or joining connection can fill the server without occupying a seat. Transport state draining after the session closes its connection is outside the active count. Worker-group measurements include mork's work on those threads and cannot establish a hard ceiling on third-party allocations (B-HFQL4VYHNZAJF3MU).
