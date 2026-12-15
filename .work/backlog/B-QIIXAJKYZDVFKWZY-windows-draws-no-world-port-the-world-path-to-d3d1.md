---
created: 2026-12-12
priority: '1'
---

# B-QIIXAJKYZDVFKWZY Windows draws no world: run sokol's OpenGL backend on Windows (gl-first)

## Why
Windows is a target (D-ZUBHZMHMKQ6HQSFA), but its client draws no terrain, sky, carried light or actors. Every world piece is GL-only, and `window_main.c` turns the world off on D3D11. A player on Windows sees nothing of the world.

## Notes
- **Ruling (2026-12-13, `gl-first`):** run sokol's OpenGL backend on Windows now; port to D3D11 only if machines we support fall short. Needs GL 4.3 compute and storage-buffer capacity checked on a real Windows machine, and GL loading for the direct GL calls outside sokol.
- **If D3D11 is ever needed later:** the order is the world target and its blit, sky, carried lights and the light check, then terrain, then actors (D-URTLLUTTZOJWYH3K).
- **Checking it:** CI's `windows-run` is headless and proves no rendering; verifying GL 4.3 compute, adapter naming, timer queries and Windows thread-CPU timing (`QueryThreadCycleTime` vs `GetThreadTimes`'s ~15.6 ms tick) needs a real Windows host with a GPU.
- Asked on sheet `drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json` on the mork shelf (2026-12-13).
