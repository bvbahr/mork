---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you work on networking, transport or the wire protocol
  - you choose or change the crypto provider, QUIC or TLS settings
  - you test networking under wine or on Windows
refs:
  - core/Cargo.toml
  - core/src/net/tls.rs
---

# D-2ALCNHCOIESHETD5 Networking: quinn and rustls inside the core, the C side only pumps

## Context
Client and server talk over QUIC. The stack spike ran quinn with rustls in the core on loopback, with the C side only pumping the core.

## Decision
- Networking is quinn plus rustls inside the shared core, on a runtime the core owns. The runtime talks to the client's API thread, and to the server's sim thread (D-NQZOY45L24TQMRQ7), only through fixed-capacity queues; the C side only pumps.
- ring is the crypto provider, kept when it was revisited as trust on first use landed (slice identity, 2026-12-07).
- Not locked in:
  - multi-thread runtime versus a single I/O thread on the client (lean single);
  - the spike's wire framing.

## Why
- QUIC gives encryption, multiplexed streams and datagrams without a protocol of our own, and it is a library the Rust side already has.
- Keeping the runtime inside the core means the C API never sees async, callbacks or threads (D-WAITJHUJJGGWCIPM).
- A single I/O thread is enough for one connection and keeps the thread budget and allocation attribution simple.
- ring lacks post-quantum key exchange; aws-lc-rs has it, but would bring cmake, nasm and OpenSSL-licensed code into the build and the Windows cross-build, to protect game traffic recorded now against its being broken later, which is worth less.
- Wine rejects quinn's ECN and packet-info socket options, so tests under wine need a plain-UDP path; that path is a test aid, not what ships.

## Consequences
- The client's thread count is decided when the thread budget is written, not by the runtime's default.
- CI's windows-run job joins over quinn's real socket path on real Windows, so the wine plain-UDP path is no longer the only Windows proof.
