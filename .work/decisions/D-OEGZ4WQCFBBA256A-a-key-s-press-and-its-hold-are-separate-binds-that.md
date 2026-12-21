---
status: accepted
importance: structural
date: 2026-12-22
read_if:
  - you bind an action to a key, or give a key a second meaning
  - you add crouch, prone or another action a key's hold starts
  - you add a one-shot action to the input
refs:
  - client/src/press_hold.h
  - client/src/walk.c#KEYS
  - server/src/pilot.rs#Pilot::stall
  - core/src/content/client.rs#ControlsContent
---

# D-OEGZ4WQCFBBA256A A key's press and its hold are separate binds that exclude each other, and the client says which one fired

## Context
Many of mork's binds will sit on a held press beside another on a plain press of the same key: F takes hold of a ladder on a hold and lets go on a press, and C is to crouch on a tap and go prone on a hold (D-Q444HUINPIEZKE4O).

## Decision
- Within one input context a physical key carries either one level, or at most one press and one hold. A hold never also fires the press, and a press never starts the hold. Another context may use the key for something else, as an open panel does (D-UHPSJ722ZYLIDYK3). The hold time is content.
- The client resolves which one fired, and a firing travels as the action of one input. An input that carries an action keeps its place in every queue, as one that builds does. A firing acts once, in the order fired, or is dropped and never repeated.

## Why
- The owner's rule (2026-12-18): pressing a key and holding it are two binds that must work exclusively of each other.
- Timed on the client, the hold needs no counter in the predicted step, where folding overdue inputs and turning a silent player neutral would read as releases.
- Counting presses on the wire instead loses the order of a grab and a let-go that fold together, and a count wraps and outlives a placement. An input that keeps its place has neither trouble, and builds already had the rule.
- Holding a stalled player's actions until it steps would keep queue places through a stall of any length; the player holds the key again.

## Consequences
- A press on a key that also has a hold fires on release, later than on key-down. A key without a hold is not delayed.
- An input behind an action waits a tick.
- The walking keys are still a table in C with one row a key, held by a test. When they move into content (B-VXMLRC5DXCKQLQL7) the content check takes the rule over.
