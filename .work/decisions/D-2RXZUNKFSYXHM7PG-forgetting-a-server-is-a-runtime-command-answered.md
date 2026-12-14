---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you change the known servers file or the forget-this-server flow
  - you add a C API command that touches the player's files
refs:
  - core/src/net/client.rs#forget
  - capi/src/state.rs#forget_server
  - client/src/visit.c#visit_forget
---

# D-2RXZUNKFSYXHM7PG Forgetting a server is a runtime command answered through the view, waited for no longer than a join

## Context
The owner's forget-this-server (D-PGXHPDFUMPM7NPDX) rewrites the player's known servers file, which another client of the same player may hold locked. Pinning and judging a key already run on the core's runtime, and the C client's frame thread must not wait on file I/O.

## Decision
Forgetting a server is a command to the core's runtime, like a pin or a judgement, and its result comes back through the view: forgetting, then forgotten, or failed naming the file. The client waits for it no longer than for a join, and while it waits shows a forgetting screen with no button to press again.

## Why
One way for the player's files to be changed keeps one lock and one place where they can fail. A blocked frame thread freezes the window, and a button pressed again while the first press waits would race it. A held lock must end in a screen that says why, never in a dead button.

## Consequences
A forget that runs out of time has no automated test yet; the failed forget's screen is tested with a folder that cannot be written.
