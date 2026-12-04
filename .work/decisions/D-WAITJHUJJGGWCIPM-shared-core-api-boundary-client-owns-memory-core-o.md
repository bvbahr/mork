---
status: accepted
date: 2026-12-04
read_if:
  - you add or change a function, type or view across the C/Rust boundary
  - you decide whether work belongs in the C client or the Rust core
  - you add threads, an allocation or panic handling in the core
  - you add an asset feature such as textures or materials
refs:
---

# D-WAITJHUJJGGWCIPM Shared-core API boundary: client owns memory, core owns logic, no graphics in core

## Context
The C client links the Rust shared core through cbindgen (D-EXHBTKQYWWCHTYMC). The boundary has to fit static allocation (D-PSG42SGCEEZ762OS), keep rules in one place, and stay narrow enough that logic does not leak into C. Each sibling prototype (td1, arpg2) relearned skelly-assets' quirks in its own loader.

## Decision
- The C client does only what needs a GPU, an audio device, a window or a person: upload, draw, play, UI and input. Every rule, all parsing, meshing, lighting, posing, prediction, worldgen and networking live in the core.
- The core knows nothing about graphics. It produces data in neutral layouts (vertex data, pose palettes, image bytes as the asset holds them), and the client alone chooses GPU formats, pipelines and texture compression.
- The client owns the memory budget. It asks the core for its footprint, allocates one block, and hands it to init with the API version. A version mismatch is refused.
- The interface uses opaque handles, fixed-layout plain data and explicit tagged unions. The client asks and the core never calls back. Views are borrowed and stay valid until the next pump.
- The core aborts on panic, loudly, with as much diagnostics as possible. Expected failures are result codes.
- The API is called from the client's main thread only. The core runs its own fixed worker pool, and calls may be parallel inside. The client keeps its own threads only for what must be in C, such as the audio callback.

## Why
- Rules in one place: the server needs bodies, poses, light and worldgen too, so the core holds them once, and asset quirks are handled once.
- Graphics stay out of the core because GPU formats differ per backend and change with the renderer. A core that knew them would couple game logic to the client's rendering choices.
- One budget, owned by the client, lets one clamp to a share of system memory cover the core's pools, the client's arenas and the UI script heap.
- No callbacks means no re-entrancy and no unwinding across the boundary. A core whose state is broken cannot be trusted, so aborting is honest, and diagnostics make it useful.
- sokol_gfx is single-threaded and the heavy CPU work is in the core, so a single-threaded API loses nothing. Recording graphics commands from several threads is not available through sokol and would not help on Iris Xe.

## Consequences
- Each new asset feature (textures, materials, morph targets) needs core-side parsing plus surface in neutral form. The client then picks the GPU representation.
- pump only merges finished work and does bounded synchronous work, so it never stalls a frame.
- Threads are budgeted in config across the client main thread, audio, core workers and an in-process server, so single-player on a 4-core machine does not oversubscribe.
- The generated header is never committed. One C test compiles against it and drives a headless session; gameplay tests stay in Rust.
- If the surface grows past a few dozen functions, logic is leaking into C.
