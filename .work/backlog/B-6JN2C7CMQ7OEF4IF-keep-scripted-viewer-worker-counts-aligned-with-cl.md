---
created: 2026-12-12
---

# B-6JN2C7CMQ7OEF4IF Keep scripted viewer worker counts aligned with client content

## Why
Worker CPU dominates the viewer opening. A content change can move the player's join without moving the measured viewer's, leaving the budget to judge a different client.

## Notes
- task/join-split: server/tests/support/mod.rs#start_holding_nothing fixes worker_threads at two while client/src/launch.c takes it from settings. Have the judged viewer follow the same content (content/local/client.ts) and check that changing the count moves both configurations.
