# Design

## Problem
Deadvox showed the game is worth making, but it is browser-only and has no server. Its multiplayer plan
(lockstep between peers) was never exercised, and it scales badly with a living world. Multiplayer is the
reason mork exists, so the architecture has to start from an authoritative server.

## Approach
The settled rulings are decision records; `dev-proc find` routes to them. The shape:

- **Two binaries, one core.** The Rust shared core holds every rule both sides need: sim types,
  worldgen, movement and collision, content loading, protocol codec, actor composer, networking. The
  server links it natively; the C client links it as a static library through cbindgen and owns platform,
  rendering, audio, UI and input. Single-player is the server as a child process on loopback (D-B55FU43Y54ZJ5EEM).
- **State is truth, events are hints.** Versioned state per subject, an ordered event fast path, a refetch
  on any gap. Derived data (light, meshes, untouched terrain) is never networked or saved.
- **Bounded by construction.** Everything mork owns lives in blocks sized exactly from declared capacities
  and the loaded content, and frozen once filled (D-PSG42SGCEEZ762OS, D-VJ4AJBXXRDPTBKNA); third-party heap
  is a named exception. A full table rejects, visibly.
- **Data drives everything that is not mechanism.** Light emitters, loot odds, GameTimeFactor, spawn
  kits and capacities are content or config values.

## Alternatives considered
Recorded in the decision records together with their rulings. The founding survey material was in `riff/`
beside this file until the records sweep of 2026-12-08 deleted it; git keeps it.

## Risks & open questions
Skylight, the chunk size, the build tool and the C client's discipline are settled in decision records. Still open:
- Prediction scope beyond own movement: block placement is designed and in execute (`slice/predict-build`), while held items remain open.
- Snapshot rates per actor priority: measured with hundreds of actors (horde).