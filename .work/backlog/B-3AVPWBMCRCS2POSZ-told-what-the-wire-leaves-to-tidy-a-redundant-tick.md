---
created: 2026-12-21
---

# B-3AVPWBMCRCS2POSZ told: what the wire leaves to tidy: a redundant tick datagram, a cause named for a full frame, an unreported pop count, a sender that walks every slot

## Why
Left by slice/told, each small and none in the way of play.
- The per-tick `Tick` datagram (59 bytes with transport, 14 kbit/s) says nothing that part 0 of `Actors` does not once a client has an actor. It is worth folding when the downlink needs room (303 to 309 of 500 kbit/s at 128 actors).
- `Cause::FullFrame` means a told set that is incomplete or overloaded; the name is from before the wire and misleads whoever reads a report.
- `Told::pops` counts actors that came back after their horizon and only tests can read it, so a play session cannot say whether pops happen.
- The sender and the told set walk every actor slot each tick. No cost was measured at 1,024 slots, the most a server may declare.

## Done-when
- Each is done or dropped with its reason, the slots' walk by a measurement at 1,024 slots before a server declares that many.

## Notes
TODO
