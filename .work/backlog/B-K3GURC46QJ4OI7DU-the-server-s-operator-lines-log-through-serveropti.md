---
created: 2026-12-10
---

# B-K3GURC46QJ4OI7DU The server's operator lines log through ServerOptions::log

## Why
A server operator reads the server's lines in two streams, the binary's prints and the library's log, so a failure's detail and the lines around it (start-up, counters) can land apart. One way of logging keeps the detail D-WKXBE4UQWRSC7MZS asks for where the operator looks (task/decline-detail found the split).

## Notes
The server's other lines for an operator (its start-up lines and its counters, `server/src/main.rs`) are printed by the binary, while the library logs through `ServerOptions::log`. A later failure path an operator meets logs through the same function, so one way of logging holds for the server (D-WKXBE4UQWRSC7MZS). From task/decline-detail (U-AOFUG2QT6VNTECGN).
