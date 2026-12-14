---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - changing Predictor::rebase or the walk's fallback reasons
  - a test waits for a live replay cursor
refs:
  - core/src/predict.rs#Predictor::rebase
  - core/src/predict.rs#Why
---

# D-RQFWYSLSISYV7NTU A base past the shown horizon is a replay of no steps, not a fallback

## Context
When the server's frame reaches a tick past what the client last showed (an idle player, a late frame, the schedule's horizon overtaken), the replay has nothing left to step. Treating that as a fallback dropped the cursor, so most builds in a dig went unpredicted and tests had to wait for a live cursor by hand.

## Decision
Rebase clamps its target to the base's tick: the base itself is shown, the cursor stays live, and an overdue input folds into the next step as the server's pilot does. Fallbacks are left for a fence, a replay too far to step, or a missing input.

## Why
A replay of zero steps is the same rule as a replay of one step at the boundary, so it needs no special case; the alternative, a fallback reason of its own, made the first build after any pause unjudged and leaked into test helpers that waited around it. It is the second instance of one bug (first `==`, then `>`), now closed by the rule rather than by another branch.

## Consequences
Fallback counts measured before this change (predict-walk's frame-walk runs) counted overtaken pauses as fallbacks and are not comparable with later ones. Tests may rely on a live cursor after any idle stretch.
