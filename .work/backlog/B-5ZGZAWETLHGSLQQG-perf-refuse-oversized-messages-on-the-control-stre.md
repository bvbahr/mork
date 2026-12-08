---
created: 2026-12-07
---

# B-5ZGZAWETLHGSLQQG (perf) Refuse oversized messages on the control stream at their tag

## Why
A client can make the server buffer a control message of the largest allowed length before it is refused, so one connection can hold that much of the network runtime's heap, the server's one unbounded allocation (D-NQZOY45L24TQMRQ7). The input stream already refuses at the tag.

## Notes
The control reader (core/src/net/server.rs:181, Session::new) reads any tag through read_message, so a ChunkState header with the largest allowed length is buffered whole before want_of refuses it (server/src/session.rs). The input stream now refuses such a message at its first byte through read_frame_if; give the server's control reader its own tag set the same way. Found by the Fable review of task/input-stream.
