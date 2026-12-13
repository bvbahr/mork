---
created: 2026-12-12
---

# B-QIIXAJKYZDVFKWZY Windows draws no world: port the world path to D3D11 or run GL on Windows

## Why
Windows is a target (D-ZUBHZMHMKQ6HQSFA), but its client draws no terrain, sky, carried light or actors. Every world piece is GL-only, and `window_main.c` turns the world off on D3D11. A player on Windows sees nothing of the world.

## Notes
- **Owner call:** port the world path to D3D11, or run sokol's GL backend on Windows. A D3D11 port means HLSL for each piece, a compute port of terrain, and D3D11 storage-buffer bindings. GL on Windows depends on the driver's GL 4.3 compute support.
- **If D3D11:** the order is the world target and its blit, sky, carried lights and the light check, then terrain, then actors (D-URTLLUTTZOJWYH3K).
- **Checking it:** that needs a real Windows host (B-62X67LUUJ2HQHUJN).
- Merged from task/windows-ci: whichever path Windows draws with must also prove the D3D11 adapter name the stamp needs, the D3D11 timer queries and the Windows thread-CPU clock (GetThreadTimes ticks about 15.6 ms; QueryThreadCycleTime is finer). CI's windows-run is headless and proves none of them.
- Asked on sheet /opt/coding/share/mork/drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json (2026-12-13).
- Owner, 2026-12-13 (gl-first): run sokol's OpenGL backend on Windows now; port to D3D11 only if machines we support fall short. Needs GL 4.3 compute and storage-buffer capacity checked on a real Windows machine, and GL loading for the direct GL calls outside sokol.
