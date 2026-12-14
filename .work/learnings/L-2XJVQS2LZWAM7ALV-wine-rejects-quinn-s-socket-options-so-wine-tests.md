---
date: 2026-12-04
read_if:
  - a networked test fails under wine
  - you rely on a wine run as proof for Windows networking
refs:
  - scripts/env.sh
  - tools/harness/src/layout.rs
  - core/src/net/socket.rs
---

# L-2XJVQS2LZWAM7ALV wine rejects quinn's socket options, so wine tests need plain UDP

## Observation
Wine rejects the ECN and packet-info socket options quinn sets, so a client under wine cannot open its endpoint on quinn's default path. Tests under wine need a plain-UDP path.

## Why it matters
Wine runs therefore never exercise the socket path that ships on Windows, so passing under wine does not prove the real Windows network path.
