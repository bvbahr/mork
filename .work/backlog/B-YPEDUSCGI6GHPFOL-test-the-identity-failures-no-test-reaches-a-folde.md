---
created: 2026-12-08
---

# B-YPEDUSCGI6GHPFOL Test the player-key failures no test reaches: a folder without Unix modes, a forget past its deadline

## Why
Two player-key failures are handled but no test reaches them, so a change can break either unseen: a player's folder that cannot keep the key private, and a forget held past its deadline by another process's lock on the player's folder.

## Notes
- KeyError::NotPrivate (core/src/net/trust.rs#create_key) needs a filesystem without Unix modes; a test could mount one (a FAT image or a tmpfs mounted with fixed modes) where the runner allows it, or the check could take its answer from a seam.
- The forget deadline (client/src/visit.c#visit_step) is the visit timeout, 30 s; a test needs it shortened and the folder's keys.lock held by the test while the client forgets.
