---
created: 2026-12-08
---

# B-5WCZVCAMZCNGNNJI Server admin and operations before any public test

## Why
A server anyone can join needs a config file, an allowlist and bans, admin intents, a graceful save on shutdown and backups; without them the first public test is run by hand and a bad actor cannot be removed. Crash loss is bounded by D-NBS3LU6YPYZ5Y76P, but the rest has no record.

## Notes
From the founding review's negative space (riff review-1, Lens 3), never recorded until the records sweep of 2026-12-08. Before the first public test; the desk (server/src/desk.rs) is the operator's channel today.
- identity: an operator allowlist is also the longer-term bound on who may create a character; keep_character_after_s only slows a flood of fresh keys.
