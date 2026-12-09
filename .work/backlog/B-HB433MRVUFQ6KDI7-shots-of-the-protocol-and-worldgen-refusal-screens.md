---
created: 2026-12-04
---

# B-HB433MRVUFQ6KDI7 Shots of the protocol and worldgen decline screens

## Why
The owner judges every decline screen from shots, and two of the five declines have none.

## Notes
- The protocol-digest and worldgen-version declines need a server from another build. Their screens are checked in ui-test and differ from the shot ones only in the text from the declines content (content/local/declines.libsonnet).
- A test-only server switch that claims another protocol digest or worldgen version would reach both without a second build. The client's hello_with_digest (core/src/net/client.rs) is a client-side stand-in, not that switch.
