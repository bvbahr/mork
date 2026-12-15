---
created: 2026-12-15
priority: '1'
---

# B-FAF4YASKH62RQNCG Tell a joining client the server is full before its content stage

## Why
Since D-YQ7DUUPOZY6J7B5R a full server admits up to `capacity.joins_in_flight` connections past the seats, so that a player whose link died can take their session over. A stranger among them is handshaken, announced and may fetch the whole content payload before the seat check declines it as full. Telling it the server is full earlier, at the announcement or before the content stage, would save that bandwidth and the stranger's wait. The cost is bounded today (at most `joins_in_flight` at a time, each within the join patience), so this is a saving, not a fix.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- owner (review57 sheet, 2026-12-15): next.
