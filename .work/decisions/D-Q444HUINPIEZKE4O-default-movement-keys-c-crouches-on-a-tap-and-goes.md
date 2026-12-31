---
status: accepted
importance: structural
date: 2026-12-13
read_if:
  - you bind or rebind movement keys
  - you add crouch, prone, sprint or flight controls
refs:
  - core/src/content/keys.rs#MorkHeldKey
  - client/src/walk.c#KEYS
---

# D-Q444HUINPIEZKE4O Default movement keys: C crouches on a tap and goes prone on a hold, Shift sprints, C descends in flight

## Context
Flight's descend key was Left Shift, chosen when flight came first and nothing else wanted Shift. Sprint, crouch and prone are coming with the player's movement, and they need keys that do not collide with flight's.

## Decision
The owner's defaults: C crouches on a tap and goes prone on a press held; Shift sprints; in flight, C descends. They are defaults: the walking keys move into content (B-VXMLRC5DXCKQLQL7), where a player or a mod rebinds them.

## Why
The owner's call (2026-12-13). Shift for sprint is what players' hands expect, so it cannot also be flight's descend. Lowering the body on foot and sinking in flight are the same intent, so one key serves both by mode. Tap against hold puts crouch and prone on one key without a third.

## Consequences
C becomes a key the client holds, so content can no longer bind it elsewhere. Crouch and prone take the press and hold that F's ladder binds use (D-OEGZ4WQCFBBA256A). Shift is free until sprint takes it.
