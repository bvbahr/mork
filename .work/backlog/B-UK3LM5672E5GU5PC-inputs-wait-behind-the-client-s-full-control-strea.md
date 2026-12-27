---
created: 2026-12-27
---

# B-UK3LM5672E5GU5PC Inputs wait behind the client's full control stream

## Why
The client's network task (`serve` in `core/src/net/client.rs`) waits for each control write before it takes the next command, an input included, and before it reads a datagram. The server's credit for that stream is 32,768 bytes, some 2,340 wants. A join asks for some 27,000 chunks, 128 a frame, and the server answers one client at most 256 a tick, so above 60 frames a second the credit runs out already at a join, and the player's inputs and the others' movement wait with it. Worked out from the code on 2026-12-27, not measured. After a leap on the new ground it would last longer, since wants are put off while the squares are made.

## Done-when
- An input written while a control write waits goes out at once, shown by a test that holds the control stream full
- Datagrams are read meanwhile

## Notes
Give inputs a ring of their own in `Shared`, and let `serve` go on with them while a control write waits. To be done before the first rule that places a player in play. Found in the design of task/squares-for-clients.
