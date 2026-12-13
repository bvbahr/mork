---
status: accepted
date: 2026-12-12
read_if:
  - you port drawing to D3D11 or Windows
  - you pick up the Windows client's actors
refs:
  - client/src/window_main.c
  - client/src/terrain.c#terrain_supported
  - client/src/actors_render.c
---

# D-URTLLUTTZOJWYH3K Actors on D3D11 wait on a Windows world path

## Context
B-6AIAUXWVSCGRCF5S asked to port the actors' draw to D3D11. It was written when actors alone looked GL-only. Since then the client's whole world (terrain compute, the world target, sky, carried lights, the light check) has become GL-only, and actors draw into that world.

## Decision
task/d3d11-actors (U-N5XYGGQEIQSI5ALE) is scrapped without code. Actors on Windows follow from a Windows world path (B-QIIXAJKYZDVFKWZY), not from a port of their own.

## Why
- A port of the actors alone would draw nothing: the D3D11 client turns the world off before actors are asked.
- Widening the task to the whole world path was a scope call for the owner, settled on 2026-12-13 (`gl-first`, B-QIIXAJKYZDVFKWZY): run sokol's OpenGL backend on Windows first and port to D3D11 only if supported machines fall short.

## Consequences
The Windows client stays without a world until B-QIIXAJKYZDVFKWZY lands the Windows OpenGL world path; CI's `windows-run` job runs the cross-built headless tests on real Windows.
