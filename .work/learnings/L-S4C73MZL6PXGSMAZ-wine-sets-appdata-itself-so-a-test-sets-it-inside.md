---
date: 2026-12-08
read_if:
  - you test the player's folder or the environment under wine
refs:
  - tools/harness/src/run/client_test.rs
  - tools/harness/src/layout.rs
  - scripts/env.sh
---

# L-S4C73MZL6PXGSMAZ Wine sets APPDATA itself, so a test sets it inside wine cmd /c

## Observation
Wine sets APPDATA itself when a Windows program starts, so an APPDATA exported by the shell never reaches the client. Setting it inside the wine runner's `cmd /c "set APPDATA=…&& client …"` does; the scenario also pins LC_ALL=C.UTF-8 so the path's non-ASCII name survives the conversion.

## Why it matters
A wine test of the player's folder under APPDATA passes while testing wine's own folder, not the one it names.
