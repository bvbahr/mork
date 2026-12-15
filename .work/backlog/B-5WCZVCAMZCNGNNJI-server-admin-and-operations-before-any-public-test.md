---
created: 2026-12-08
---

# B-5WCZVCAMZCNGNNJI Server admin and operations before any public test

## Why
A server anyone can join needs a config file, an allowlist and bans, admin intents, a graceful save on shutdown and backups; without them the first public test is run by hand and a bad actor cannot be removed. Crash loss is bounded by D-NBS3LU6YPYZ5Y76P, but the rest has no record.

## Notes
From the founding review's negative space (riff review-1, Lens 3), never recorded until the records sweep of 2026-12-08. Before the first public test; the desk (server/src/desk.rs) is the operator's channel today.
- identity: an operator allowlist is also the longer-term bound on who may create a character; keep_character_after_s only slows a flood of fresh keys.
- Absorbed B-K3GURC46QJ4OI7DU: an operator reads the server's lines in two streams, the binary's prints (start-up lines and counters, `server/src/main.rs`) and the library's log through `ServerOptions::log`, so a failure's detail and the lines around it can land apart. One way of logging, through `ServerOptions::log`, keeps the detail D-WKXBE4UQWRSC7MZS asks for where the operator looks (found by task/decline-detail, U-AOFUG2QT6VNTECGN).
- Absorbed B-POK4PYL5G3AJ7QF2 (owner, 2026-12-08): a server admin shall be able to free-fly on demand without a player's body, to inspect the world, watch play or find trouble, possibly through an admin tool. Devtools' noclip (843cd0b7) covers looking around with a body only.
