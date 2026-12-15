---
created: 2026-12-14
needs: owner
---

# B-QDQDREYDYFAKGPN6 A player whose link died cannot take their session over at a full server

## Why
A session whose link dies without a goodbye keeps its connection place until the idle timeout. At a full server, the same player's reconnect is refused before the server knows who they are, so the player cannot take their session over at once, as D-PGXHPDFUMPM7NPDX promises. Letting them in means allowing more connections than players, which bounds serving tasks differently than D-LXIQ4QTCORFCS2HI does. That is the owner's capacity call.

## Done-when
The owner has chosen between the two options, and the server and decisions follow that choice:
- spare places: connections up to `capacity.players + capacity.joins_in_flight`;
- the strict cap, with the lockout until the idle timeout accepted.

## Notes
- Sheet: drive-calls/2026-12-14-rejoin-seat.ask.json on the shelf, question dead-link-place.
- Found in task rejoin-seat (U-4CCJ5T4OA3TKCWB2), which fixed the orderly-end case.
- Question moved to sheet /opt/coding/share/mork/drive-calls/2026-12-15-owner-gates.ask.json (dead-link-place), with a reserve option and the 10 s lockout stated; sheet 2026-12-14-rejoin-seat closed.
