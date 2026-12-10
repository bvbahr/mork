---
created: 2026-12-10
---

# B-ZTT7WJAHJWZYXC5T The welcome's send after admission has no deadline

## Why
server/src/session.rs sends the welcome once a seat is given with no deadline: a client that leaves the stream just enough window for the announcement and the payload, then sends Join, holds a seat of capacity.players for ever while the welcome waits. until_superseded frees it only if the same player joins again. Bound it by the join's patience.

## Notes
From the second review of task/content-fetch (a Should, deferred). Also from it (nits): the mismatched-protocol peer's scenario cannot tell that the decline's bound fired (a "decline not taken" log line would); core/src/net/server.rs#a_client_sends is a matches! list, where an exhaustive match over Tag would force a choice for a new client tag.
