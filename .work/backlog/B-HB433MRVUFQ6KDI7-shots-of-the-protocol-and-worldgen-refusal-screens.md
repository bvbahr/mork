---
created: 2026-12-04
---

# B-HB433MRVUFQ6KDI7 Shots of the protocol and worldgen decline screens

## Why
The owner judges every decline screen from shots, and two of the five declines have none.

## Notes
- The protocol-version and worldgen-version declines need a server from another build. Their screens are checked in ui-test and differ from the shot ones only in the text from the declines content (content/local/declines.libsonnet).
- A test-only server switch that claims another version would reach both without a second build. The client's hello_as_version (core/src/net/client.rs) is a client-side stand-in, not that switch.
