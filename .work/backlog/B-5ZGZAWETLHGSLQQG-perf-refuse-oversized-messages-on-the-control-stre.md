---
created: 2026-12-07
---

# B-5ZGZAWETLHGSLQQG (perf) The control stream's reader: refuse oversized messages at their tag, and carry smaller items

## Why
A client can make the server buffer a control message of the largest allowed length before it is refused, so one connection can hold that much of the network runtime's heap, the server's one unbounded allocation (D-NQZOY45L24TQMRQ7). The input stream already refuses at the tag. The reader's channel also carries 328-byte items in 10.5 KB blocks because of the protocol's largest variants.

## Notes
The control reader (core/src/net/server.rs, Session::new) reads any tag through read_message, so a ChunkState header with the largest allowed length is buffered whole before want_of refuses it (server/src/session.rs). The input stream now refuses such a message at its first byte through read_frame_if; give the server's control reader its own tag set the same way. Found by the Fable review of task/input-stream.
- Merged from B-A4FEX2CXGOYDFNLH: the session's inbound channel (core/src/net/server.rs, INBOUND_MESSAGES) carries protocol Message values, each as large as the largest variant. Box or split the large variants, then measure the item and block sizes again. Suggested: the reader's own tag set can come with a control-only message type, which leaves out the server-to-client variants; box or split what is left.
- The join's deadline is D-KYR4DJWGXA6T6D4N's; the connection cap landed in closed `task/net-heap`, and Quinn's endpoint queue measurement is B-64H7VMQE23TACTO5's.
