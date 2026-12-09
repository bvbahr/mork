---
created: 2026-12-09
priority: '3'
---

# B-WVOK6WUD2TFPMURT The ALPN's handshakeN is a hand counter, bounded by its golden test and the digest

## Why
The ALPN (mork/handshake2) is a hand counter, moved whenever the layout of Hello, Declined or the start of Announce changes. Its golden test (the_layout_a_peer_of_another_protocol_must_read_is_pinned_by_the_alpn) fails on a missed move, and the digest still declines a mismatched peer, so a collision costs a connect failure in place of a decline.

## Notes
- From task/protocol-digest (D-4Y4EBIKXBMFBDA77). Weigh deriving it, or record that the bound suffices.
