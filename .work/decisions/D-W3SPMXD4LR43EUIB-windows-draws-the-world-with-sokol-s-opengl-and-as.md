---
status: accepted
date: 2026-12-22
read_if:
  - you port drawing to D3D11 or change what draws on Windows
  - the shaders or sokol come to need more of OpenGL
  - you update the pinned sokol
refs:
  - client/src/gl.c#gl_probe
  - client/src/gl_needs.h#GlCaps
  - client/vendor/sokol_impl.c#sokol_pixel_format
supersedes:
  - D-URTLLUTTZOJWYH3K
---

# D-W3SPMXD4LR43EUIB Windows draws the world with sokol's OpenGL, and asks the machine first

## Context
The world (terrain, sky, carried lights, the light check, actors) is written for OpenGL 4.3. The Windows client was built on D3D11 and turned all of it off. The owner ruled `gl-first` on 2026-12-13: run sokol's OpenGL backend on Windows, and port to D3D11 only if machines we support fall short.

## Decision
- The Windows client is built on sokol's OpenGL backend and draws the same world with the same shaders as on Linux. Actors have no path of their own.
- Before its window opens, the client asks the machine for all the world needs, sokol's needs included, and ends with a line for the player where something is missing.
- Where the answer depends on a choice of sokol's (its pixel format, the functions it looks up, its context flags), sokol's own code from the pinned header gives it.

## Why
- sokol stops the process where it lacks something, without a word the player could act on.
- A copy of sokol's choice drifts from it: the first one asked for a stencil sokol does not ask for, and passed over a failure sokol stops at.
- If D3D11 is ever needed, the order is the world target and its blit, sky, carried lights and the light check, then terrain, then actors, which draw into the world.

## Consequences
CI's Windows job is headless and proves no drawing, so a change to what the world asks of OpenGL is tried under wine, and on a real Windows machine with a GPU.
