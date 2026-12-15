---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you add a key binding to content
  - you change how kit slot keys are bound or judged
  - you give a devtools tool a key
refs:
  - core/src/content/keys.rs#key_code
  - core/src/content/keys.rs#HELD_KEYS
  - core/src/content/client.rs#ControlsContent
  - client/src/kit_keys.c#kit_key_slot
  - client/src/walk.c#walk_step
---

# D-UHPSJ722ZYLIDYK3 Content names keys by a table of names; the client binds kit keys up to the most slots any kit may have

## Context
task/hand put the kit slot keys in the client's content (controls.kit_slot_keys), the first key a player or mod can rebind.

## Decision
- Content names a key by a name from one table whose codes are sokol's; the table grows for later bindings (B-VXMLRC5DXCKQLQL7).
- The client maps a key to a slot over the most slots any kit may have, reading no content at the key; a choice past the joined world's kit is dropped when the input is sent.

## Why
- client content is the player's own and the kit is each world's, known only at the join, so a choice past it is the player's stale idea, never a reason to end the run.
- Reading the joined content at the key crashed the client before a join (overarching review 32, finding 1); one judge at send keeps the bound in one place.

## Consequences
- No two bindings that can act at the same time share a key (owner, 2026-12-12, review-44 tool-key-overlap: amend). A devtools tool's key may share a walk or kit key, since it acts only while the panel is open and the open panel takes the press; it never shares another tool's key, the panel's own, the debug text's, the profile's or Escape, which one reserved list holds. The debug text's and the profile's keys are on it because the window takes them before the UI sees any key (`client/src/window_main.c`), so a tool bound to either would never be reached.
- Content checks every key it names (`ControlsContent::validate_keys`) together when it loads, and against the keys the client still holds for itself (the walk's and the pointer's), which the core lists (`MorkHeldKey`) and the client asserts are its own, so the two lists cannot part; moving those into content is B-VXMLRC5DXCKQLQL7's.
