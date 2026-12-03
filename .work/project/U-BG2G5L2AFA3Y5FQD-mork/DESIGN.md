# Design

## Problem
Deadvox showed the game is worth making, but it is browser-only and has no server. Its multiplayer plan
(lockstep between peers) was never exercised, and it scales badly with a living world. Multiplayer is the
reason mork exists, so the architecture has to start from an authoritative server.

## Approach
The settled rulings are decision records; `dev-proc find` routes to them. The shape:

- **Three binaries, one core.** The Rust shared core holds every rule both sides need: sim types,
  worldgen, movement and collision, content loading, protocol codec, actor composer, networking. The
  server links it natively; the C client links it as a static library through cbindgen and owns platform,
  rendering, audio, UI and input. Single-player is the server running in-process.
- **State is truth, events are hints.** Versioned state per subject, an ordered event fast path, a refetch
  on any gap. Derived data (light, meshes, untouched terrain) is never networked or saved.
- **Bounded by construction.** Pools are sized at startup from declared capacities (estimate + N%,
  clamped to a share of system memory) and frozen after content loads. Exhaustion is a visible refusal.
- **Data drives everything that is not mechanism.** Light emitters, loot odds, GameTimeFactor, spawn
  kits and capacities are content or config values.

## Alternatives considered
Recorded in the decision records together with their rulings. The survey material is on the dert shelf
(see STATE "Context & constraints").

## Risks & open questions
- Skylight across cubic chunks: the known hard problem. Spike it early (milestone `founding-spikes`).
- Chunk size: 16³ or 32³, decided by measurement on turd1. The owner leans 16³.
- Prediction scope (own movement, block placement, held items): decided by a spike and measurement.
- Snapshot rates per entity priority: measured with hundreds of actors.
- The cbindgen boundary: how wide the C ↔ Rust surface gets, and how often it changes.
- C client discipline: arenas and pools, warnings as errors, sanitizers, clang-tidy, and the build tool (CMake, Meson, or `zig cc` purely as a C cross-compiler).
- Next riff topics: actor representation and 3D pathfinding (stairs, ladders, climbing); the shape of the shared-core API.
