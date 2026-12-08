---
created: 2026-12-08
---

# B-AYIYTW7QWW5E52KW Settle whether the C client's session scenarios run on the base set or the test set

## Why
D-4YGMDV6C6WHJW46H runs tests of mechanisms on the test pack and only tests about the base set on it. The server's scenario tests now default to the test set, but scripts/client-test.sh starts its servers and clients on the base set (or overlays of it: short-view-distance, skewed, scenario), so a retune of the base set can move or break them. That may be wanted where a scenario is about the base set's world.

## Notes
Go through client-test.sh's scenarios one by one: those about how a session starts and ends move to the test set (or an overlay of it); those that measure or show the base set's world stay, and say why beside the line.
