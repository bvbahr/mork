---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you add or change a function, type or view across the C/Rust boundary
  - you decide whether work belongs in the C client or the Rust core
  - you add threads, an allocation or panic handling in the core
  - you add an asset feature such as textures or materials
  - you size, lend or free a block
refs:
  - capi/src/ffi.rs
  - core/src/lib.rs
---

# D-WAITJHUJJGGWCIPM Shared-core API boundary: client owns memory, core owns logic, no graphics in core

## Context
The C client links the Rust shared core through cbindgen (D-EXHBTKQYWWCHTYMC). The boundary has to fit static allocation (D-PSG42SGCEEZ762OS), keep rules in one place, and stay narrow enough that logic does not leak into C. Each sibling prototype (td1, arpg2) relearned skelly-assets' quirks in its own loader.

## Decision
- The C client does only what needs a GPU, an audio device, a window or a person: upload, draw, play, UI and input. Every rule, all parsing, meshing, lighting, posing, prediction, worldgen and networking live in the core.
- The core knows nothing about graphics. It produces data in neutral layouts (vertex data, pose palettes, image bytes as the asset holds them), and the client alone chooses GPU formats, pipelines and texture compression.
- The client owns the memory budget. It lends the core a process, a content and a session block, each sized by its own footprint call (D-VJ4AJBXXRDPTBKNA), and hands the process block to init. First it has the core agree the API digest, the generated header's checksum; until a digest agreed, the core refuses every call that would cross a struct the header lays out (D-MCHY5XMDLE43RFHO).
- The interface uses opaque handles, fixed-layout plain data and explicit tagged unions. The client asks and the core never calls back. Views are borrowed and stay valid until the next pump.
- The core aborts on panic, loudly, with as much diagnostics as possible. Expected failures are result codes.
- The API is called from the client's main thread only. The core runs its own fixed worker pool, and calls may be parallel inside. The client keeps its own threads only for what must be in C, such as the audio callback.
- Boundary rules, from the spike review:
  - The core never forms a mutable borrow over memory a core worker can reach; shared state is split from API-thread state or uses interior mutability.
  - The client frees or reuses a lent block only after that block's own release contract returns ownership: the session through the view showing it released, the content through a successful content release, the process through a successful shutdown (D-VJ4AJBXXRDPTBKNA). A failed call never returns ownership.
  - Expected failures (bind, connect, a declined join, a full queue) are result codes, never panics, on any thread.
  - Network arrival order never reaches the sim; inputs are applied at tick boundaries in a defined order.
- The misuse the API can detect (double init, calls after shutdown, null handles) is an error, a result code.

## Why
- Rules in one place: the server needs bodies, poses, light and worldgen too, so the core holds them once, and asset quirks are handled once.
- Graphics stay out of the core because GPU formats differ per backend and change with the renderer. A core that knew them would couple game logic to the client's rendering choices.
- One budget, owned by the client, lets one check cover the core's blocks, the client's arenas and the UI script heap.
- No callbacks means no re-entrancy and no unwinding across the boundary. A core whose state is broken cannot be trusted, so aborting is honest, and diagnostics make it useful.
- sokol_gfx is single-threaded and the heavy CPU work is in the core, so a single-threaded API loses nothing. Recording graphics commands from several threads is not available through sokol and would not help on Iris Xe.
- A mutable borrow over memory another thread reads is undefined behaviour even when nothing visibly breaks; it surfaces later as a heisenbug after a compiler upgrade or a new field.
- A client that frees a block the core still uses corrupts it, so each block has one explicit signal of completion. The session's release waits for workers, so its completion shows in the view; the content's release can return ownership at once, after checking that no reader remains.
- A panic aborts the game, so a refused port or a full queue must not be one; these happen on healthy machines.
- Arrival order is nondeterministic, so letting it reach the sim would break replays and determinism (D-276Z5EFVMZJ73CIW).
- Misuse the core can detect is cheap to return an error for and expensive to debug once it corrupts a block.

## Consequences
- Each new asset feature (textures, materials, morph targets) needs core-side parsing plus surface in neutral form. The client then picks the GPU representation.
- pump only merges finished work and does bounded synchronous work, so it never stalls a frame.
- Threads are budgeted in config across the client main thread, audio, core workers and the single-player server's process (D-B55FU43Y54ZJ5EEM), so single-player on a 4-core machine does not oversubscribe (B-5PIZLSVGDH6XIX45).
- The generated header is never committed. One C test compiles against it and drives a headless session; gameplay tests stay in Rust.
- Each new function is asked whether it moves logic into C; a count of functions says little, since the C API is the public contract for replacement clients (D-3HPAQES75JLJC2T7, owner 2026-12-08).
