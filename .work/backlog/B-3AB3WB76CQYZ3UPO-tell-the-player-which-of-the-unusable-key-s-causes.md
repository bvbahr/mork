---
created: 2026-12-08
---

# B-3AB3WB76CQYZ3UPO Tell the player which of the unusable key's causes it is

## Why
mork_core_init gives one result, and one start failure kind, for every unusable key: readable by others, damaged, or in a folder that cannot keep it private. The reason text names the cause, but content can word only the kind, so the player reads one sentence of advice for three different mends.

## Notes
KeyError's variants (core/src/net/trust.rs#KeyError) already tell the causes apart; StartFailure (core/src/content/start_failures.rs#StartFailure) and content/local/start_failures.libsonnet would gain a kind each, and MORK_API_VERSION bumps.
