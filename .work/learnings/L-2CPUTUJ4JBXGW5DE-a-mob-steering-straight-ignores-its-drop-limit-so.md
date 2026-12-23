---
date: 2026-12-23
read_if:
  - you judge a change to routes by how long mobs hunt
refs:
  - server/src/sim.rs#routed
---

# L-2CPUTUJ4JBXGW5DE A mob steering straight ignores its drop limit, so a hunt that counts time not hunted favours mobs without a route

## Observation
Routes drop at most the class's `drop_limit_m`, while a mob without a heading walks straight at its player and off any cliff. On seeds 7, 29 and 14, better routes left hunters standing on cliff tops above players who had dropped, and the count of ticks not hunted rose. The older whole-field code with five times the budget gave the same rise, so stopping fields was not the cause.

## Why it matters
A hunt can look worse because more mobs have routes. Split the count by who has a route, and by height above the player, before blaming the route finder.
