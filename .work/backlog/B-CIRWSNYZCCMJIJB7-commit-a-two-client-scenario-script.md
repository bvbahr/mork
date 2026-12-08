---
created: 2026-12-07
---

# B-CIRWSNYZCCMJIJB7 Commit a two-client scenario script

## Why
The owner's two-client check was run by hand; a script makes it repeatable on rob1.

## Notes
The check was two windowed clients on one server, each seeing the other's player walk. Add it to bundle-run.sh's list beside frame.sh (D-ZPKOLVF6FK4D3ZIK): one server, two windowed clients on the real display, each client's log showing the other as a remote actor.
