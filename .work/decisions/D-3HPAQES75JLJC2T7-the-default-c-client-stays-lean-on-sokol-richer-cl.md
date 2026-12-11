---
status: accepted
importance: structural
date: 2026-12-07
read_if:
  - you consider another platform, window or graphics library for the client
  - you add a feature to the default client that is not needed to play or to measure
  - you shape the core's C API
refs:
  - capi/src/lib.rs
  - client/vendor/sokol_impl.c
---

# D-3HPAQES75JLJC2T7 The default C client stays lean on sokol; richer clients come later on the C API

## Context
The client is C on sokol (D-EXHBTKQYWWCHTYMC). Play on the dig slice raised the platform layer (mouse look, later gamepads and audio) and the graphics ceiling (sokol_gfx is a portable subset over GL 3.3, D3D11, Metal and WebGPU, with no bindless, and indirect drawing (`sg_draw_indirect`) only as a draw call, not a GPU-driven pipeline), and SDL3 with or without SDL_GPU was weighed. Measured headroom on the reference machine is wide (terrain GPU p99 about 5 of 7 ms, frame CPU p99 3.6 of 8 ms at a 128 m view).

## Decision
The default client stays on sokol and stays lean: it carries what play and measurement need and works within sokol's constraints, using a native escape hatch for a single pass before considering another library. A better or more ambitious client is a separate client, written by us or by others, against the core's C API once that API is settled.

## Why
A lean reference client keeps the seam honest and the iteration fast; the owner chose sokol over raylib and Godot after td1's comparison. Moving the platform or renderer would rework or rewrite the client for gains nothing measured yet needs. Putting ambition into a later client instead makes the C API the public contract for replacement clients: every rule lives in the core, so any client that links it plays the same game.

## Consequences
The C API is held to the standard of a public contract a client we did not write must be able to build on: complete for play, documented at the header, stable once nailed. A feature that only a richer client would want is not added to the default client. Revisit if a measurement shows a sokol limit blocking the default client's own goals.
