---
created: 2026-12-10
---

# B-K3GURC46QJ4OI7DU The server's operator lines log through ServerOptions::log

## Why
TODO: the need or problem, and who has it.

## Notes
The server's other lines for an operator (its start-up lines and its counters, `server/src/main.rs`) are printed by the binary, while the library logs through `ServerOptions::log`. A later failure path an operator meets logs through the same function, so one way of logging holds for the server (D-WKXBE4UQWRSC7MZS). From task/decline-detail (U-AOFUG2QT6VNTECGN).
