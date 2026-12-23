---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change how a flow field is built, ordered, dropped or read
refs:
  - server/src/nav/routes.rs#look
  - server/src/nav/routes.rs#follow_goals
  - server/src/nav/field.rs#stopped
---

# D-54PSN3WD2TXJ5IWF A route field stops at its followers, and whoever it does not cover waits a turn

## Context
Nearly nine tenths of what builds spent on fields they finished went to goals their hunters had left by then, and 256 hunters on new ground first had a route some 900 ticks in, where they remember a player for 150.

## Decision
- One lookup, inside the field's own box, gives a follower's cell to looks and headings alike. A column it needs and finds unbuilt is ground the build must have, and is built on the budget.
- A build looks for its followers as it goes and stops a short walk past the farthest it finds. A field gives no cost from its stopping key on. Once one is found, it goes on for the others only while no hunter without a route waits for another goal.
- The next goal is the one whose hunters have together waited longest for a route to it. A wait ends however the route came.
- A hunter the field does not cover marks its own goal's slot, never the build under way, and steers straight meanwhile. Marked slots wait until every hunter has some route.

## Why
Fields sized to their followers cost what the pursuit needs and not what the box holds. Costs only ever settle in key order, so one number tells final cells from tentative ones. A mark on the slot cannot restart a build, so asking on every tick costs nothing. Counting a cohort's wait keeps a pack that changes target from passing a lone hunter over for good.

## Consequences
- A hunter with a long way round can lose its turn while others wait, and nothing bounds that wait. The owner accepted it (2026-12-22, zombie-routes, long-way-round = accept).
- It merged over its own bound: on cold ground hunters spend 20.8 ± 10.6 more ticks in 1,000 not hunting, where 15 was the most (the owner, 2026-12-22, cliffs-and-words, merge-following = merge). A mob with a route keeps to a cliff's top, where one without walks off the edge. Drops in routes are not built: the horde's zombie takes no route (D-4CAVBY52XNUR55NB).
- Where the ground changes on every tick, no route is promised, since a change to a column the build has read restarts it (D-LL4DCYJ4OKNMGWCJ).
