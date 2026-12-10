---
status: accepted
date: 2026-12-04
read_if:
  - you change the join, the handshake messages or the ALPN
  - you add a reason a join is declined
refs:
  - core/src/protocol.rs
  - core/src/protocol.rs#PROTOCOL_SOURCES
  - server/src/session.rs#join
  - core/src/net/client.rs
---

# D-HH3NYQT5LVTDT3SP A join is admitted only after both ends have judged the other

## Context
The protocol version travelled only in the ALPN, so a skewed peer looked like a server that could not be reached. The first cut also let a client decline content skew only after the server had admitted it, which counted the session clean and would spend a slot.

## Decision
The client's hello carries the core's protocol digest (D-4Y4EBIKXBMFBDA77) under the ALPN mork/handshake3; the server answers with its announcement or declines the join; the client then joins or declines with a code and its detail; only a join is admitted. Declines are codes in the C API, appended and never renumbered, whose text the client takes from its own content. The ALPN moves only with the layout a peer of another protocol must still read: Hello, the Declined of ProtocolDigest and the start of Announce, held by a golden test (D-4AKEMTYWHOHIXSMO). Any other change to these messages moves the protocol digest alone, and is declined with a reason. The protocol digest covers the shared files' schema (`PROTOCOL_SOURCES` holds `content/shared.rs`, `identity.rs` and `content/{actors,assets,blocks,dolls,worldgen}.rs`), so schema skew is a `ProtocolDigest` decline.

## Why
A player told no must learn why, and an operator must see skew: both need a reason on the wire before anything is spent on the session. Text from client content lets modders and translators word it, and the server never needs the player's language.

## Consequences
Joining costs one more small round trip. A peer on another ALPN still sees a connect failure, now only when the layout the ALPN names moves it, which its one-line pin holds (D-4AKEMTYWHOHIXSMO); a peer of another protocol digest under the same ALPN is declined with a reason.
