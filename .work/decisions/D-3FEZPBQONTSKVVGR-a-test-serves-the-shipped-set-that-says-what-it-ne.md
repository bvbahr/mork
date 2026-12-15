---
status: accepted
date: 2026-12-15
read_if:
  - you add a content set for a test, or a fixture set that mirrors a shipped one
  - you change the playtest set or window-ui's denied phase
refs:
  - content/sets/playtest.content.ts
  - tools/harness/src/run/window_ui.rs#phase_changed_and_forget
---

# D-3FEZPBQONTSKVVGR A test serves the shipped set that says what it needs: window-ui's denied phase serves the playtest set

## Context
window-ui's denied phase needed a server that grants the devtools to nobody, and had its own fixture set for it, devtools-denied. The playtest flavour (task/devtools-playtest) is a set saying the same thing for playtesters: the grant to nobody, with the panel off on its client half, which the denied phase never reads since its client runs its own content.

## Decision
One set says one thing: window-ui's denied phase serves the playtest set, and devtools-denied is gone. A test that needs what a shipped set already says serves that set rather than a fixture of its own.

## Why
Two sets saying one thing drift apart by hand, and the one that ships would be tested nowhere. Served by the test, the playtest set is proved in the shape playtesters get: its server's grant, its start line `devtools grant nobody`, and a base client denied flight against it.

## Consequences
A change to the playtest set's server half is a change to what window-ui's denied phase proves; a playtest that wanted a grant would need the phase to move to a set of its own.
