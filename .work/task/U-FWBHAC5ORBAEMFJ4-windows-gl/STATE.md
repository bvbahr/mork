---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - The windowed client for Windows is built on sokol's OpenGL backend, and every world piece it draws on Linux (terrain, sky, carried light, actors, the light check and the shot) is compiled in and asked for there
  - A Windows machine whose OpenGL lacks what the world needs is told so in a content line and in the log, and does not crash
  - On a real Windows machine with a GPU the client draws the world, its shot matching Linux's by eye, and its log names the adapter and its GPU and CPU timings (the owner or a machine the owner names)
awaiting: owner
awaiting_since: 2026-12-22
---

# task/windows-gl

## Purpose
A player on Windows sees the world, drawn by the same shaders as on Linux, or is told why their machine cannot draw it.

## Scope
In: the Windows client on sokol's OpenGL backend; loading the OpenGL calls the client makes itself; asking the machine first and refusing in words.
Out: a D3D11 path; the windowed client in the Windows package and in CI (Harvest).

## Context & constraints
The Linux client's picture and frame time stay as they are. wine with llvmpipe gives OpenGL 4.5 here, and `MESA_GL_VERSION_OVERRIDE=3.3` a machine that falls short; neither says anything of a real driver.

### Origin
Promoted from backlog: B-QIIXAJKYZDVFKWZY Windows draws no world: run sokol's OpenGL backend on Windows (gl-first)

### Why
Windows is a target (D-ZUBHZMHMKQ6HQSFA), but its client draws no terrain, sky, carried light or actors. Every world piece is GL-only, and `window_main.c` turns the world off on D3D11. A player on Windows sees nothing of the world.

### Notes
- **Ruling (2026-12-13, `gl-first`):** run sokol's OpenGL backend on Windows now; port to D3D11 only if machines we support fall short. Needs GL 4.3 compute and storage-buffer capacity checked on a real Windows machine, and GL loading for the direct GL calls outside sokol.
- **If D3D11 is ever needed later:** the order is the world target and its blit, sky, carried lights and the light check, then terrain, then actors (D-W3SPMXD4LR43EUIB).
- **Checking it:** CI's `windows-run` is headless and proves no rendering; verifying GL 4.3 compute, adapter naming, timer queries and Windows thread-CPU timing (`QueryThreadCycleTime` vs `GetThreadTimes`'s ~15.6 ms tick) needs a real Windows host with a GPU.
- Asked on sheet `drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json` on the mork shelf (2026-12-13).


## Next
Hold: A run on a real Windows PC with a GPU, criterion 3. The owner, 2026-12-26: likely able to do it on Monday 28 or Tuesday 29 December, so the folder and the list of what to look at are ready by then

The folder for the PC is ready, built from 20fad1144: gpc21:/scratch/agent2/mork/windows-play/folder, with README.txt as the list of what to look at, shot.bat for the picture to compare with Linux's (shot-linux.png beside it) and play.bat to play. The owner has a link to it as one zip. Both start files were tried under wine on 2026-12-27: the picture comes out, exit code 0, and shows by eye what Linux's shows; the play file joins and places the player. What comes back is the folder logs and shot-windows.png: the lines 'gpu vendor', 'timing gpu' and 'timing frame' of logs/client-shot.log are criterion 3's. Then close.

## Evidence
- Criterion 1: the Windows client under wine draws terrain, sky, fog, a zombie and carried light; its shots against Linux's differ noticeably in 75 of 921,600 pixels (terrain, 32 m view) and in none (16 m view). The light check and the shot run there.
- Criterion 2, under wine, each with its line for the player, its cause in the log and exit 1: OpenGL held at 3.3; and, by faults put in for the run and taken out again, a missing function, a missing extension, no accelerated format, too few uniform components (272beee6), an address that is none for `glBindTexture` and for `wglGetExtensionsStringARB`, and a pixel format the driver does not describe (d1e6f569). The probe and sokol took the same pixel format.
- Review (astra): FIX FIRST 3, then in verification two still open: an address that is none, and a search for a format unlike sokol's. Both are closed in d1e6f569, by the lead, by running sokol's own search; that commit has had no second reader.
- On the merged tree (78c4e6a3): check, analysis, build-windows, the full suite (1955 passed, 22 skipped) and CI 51110037521 (linux, windows, windows-run) pass.
- The owner (sheet cliffs-and-words, 2026-12-22): gpu-words = keep.

## Harvest
- [x] decision: Windows draws with sokol's OpenGL and asks the machine first (D-W3SPMXD4LR43EUIB, for D-URTLLUTTZOJWYH3K)
- [x] backlog: `windows-stage.sh` stages no windowed client, content or assets, and CI never runs the windowed client (B-XOPKH7ERIAGL75NX)
- [x] backlog: on Windows GPU memory reads `unknown`, and thread CPU times come in steps of about 10 ms (GetThreadTimes) (B-PWIWH7OMNACCARXN)
