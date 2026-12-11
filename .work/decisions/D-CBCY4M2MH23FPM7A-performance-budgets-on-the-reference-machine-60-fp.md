---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you measure a frame, a tick, memory, bandwidth or load time against a target
  - you decide whether a perf gap must close before a unit ends
refs:
  - capi/src/state.rs#pump
  - capi/src/timings.rs
  - scripts/frame.sh
  - core/src/thread_cpu.rs#used
  - server/src/stats.rs#ServerStats
  - server/tests/support/mod.rs#assert_tick_budget
  - server/src/residency.rs#wait_built
  - tools/harness/trials.json
---

# D-CBCY4M2MH23FPM7A Performance budgets on the reference machine: 60 fps with the world rendered at 720p

## Context
Every unit accounts for its performance (D-N7G7P7MV55V2NHX2) on the reference machine (D-RU5OXNOXJ2EKDEIZ). These budgets were set on rob1's numbers, and rob1 is the reference machine again: an i7-6820HQ with 32 GB, a 2013 Radeon HD 8890M and a 1080p 60 Hz screen. The owner confirmed them on rob1's Radeon HD 8890M, not its Intel HD 530 (2026-12-10, budgets-after-move sheet): the frame, the view distance and the GPU and memory budgets are judged as set, and a unit is judged against them on valid measured runs. The founding spikes measured on rob1 at 1280x720, on the first hardware GPU they found, which may not have been the Radeon (D-MGVB3Y5TZOICNH6Y): terrain's camera pass 6.4 ms plus 1.1 ms of flashlight shadow, 300 posed humanoids 5.6 ms of GPU, remesh spikes of 3.1–3.4 ms p99 on the main thread, posing 300 actors 2.4 ms in the client.

## Decision
The owner set the frame: rob1 holds 60 fps in play, with the world rendered at 1280x720 and scaled to the screen; the UI draws at native resolution. The rest follows from that frame and the 30 Hz sim:
- Client frame, 16.7 ms: GPU at most 14 ms p99 (terrain and its shadows 7, actors 4, UI and post 1, the rest headroom); main-thread CPU at most 8 ms p99, with no single system over 3 ms in any frame, so meshing and streaming stay off the main thread.
- View distance, set by the owner (2026-12-04): 128 m horizontally and 48 m vertically on rob1, far terrain coarsened; every budget here is measured at that view distance.
- Players: a server is sized for 8 and tested with 2 (owner, 2026-12-04).
- Server tick, 33.3 ms at 30 Hz: at most 8 ms p99 under the milestone's own load, a quarter, so the single-player server's process (D-B55FU43Y54ZJ5EEM) and later hordes fit beside the client (B-5PIZLSVGDH6XIX45). A tick full of edits is still a tick, held to the same 8 ms (`desk.full_tick.cpu`, an edit's mean CPU times the edits a tick takes). World generation's work, which the sim waits on when a load falls due, at most 8 ms p99 (`world.generation`). Owner, 2026-12-11, scenario-budgets sheet.
- Memory: client at most 2 GiB resident and 1 GiB of GPU memory on rob1; elsewhere a share of system memory, never below rob1's (owner, 2026-12-04), so a stronger machine sees farther while rob1 stays the floor that is tested; the client's blocks' total stated at each freeze (D-VJ4AJBXXRDPTBKNA); the server's block sized from its declared capacities and frozen when it starts (D-NQZOY45L24TQMRQ7), its total stated at freeze.
- Bandwidth per player: at most 256 kbit/s down in steady play and 64 kbit/s up; chunk streaming may burst to 8 Mbit/s while a player crosses new ground. Players standing are steady play, so their busiest connection is held to the 256 kbit/s, not the burst (`stand.busiest`; owner, 2026-12-11).
- Startup and join: client to its first frame within 3 s, counted from a cold GPU as a player meets it (owner, 2026-12-04), so the GPU's wake is started at launch alongside the rest of startup; join to a playable view within 5 s on a LAN.
Each is measured on the reference machine by the standing frame scenario and the world scenario (`scenario::world`), the server's figures judged by the measured scenarios against the budgets `tools/harness/trials.json` gives (D-XZPKTZAKR3B25SHE), under a stamp that names the GPU and the render path (D-NBONQOCRU2UWE2FN), on the powersave CPU governor, the owner's setting, which roughly doubled CPU timings against performance on rob1 (L-B4FDU6J4UGHQGRBS): GPU time per frame from timer queries; the main thread's CPU per frame and per named system, each percentile given as the bounds of its histogram bucket; the server's tick time, read as the sim thread's CPU time with its wall time beside it as the host's health (owner, 2026-12-08: a loaded host's wall time is mostly waiting for a CPU; `core/src/thread_cpu.rs`, `server/src/stats.rs#ServerStats`), and its steady send rate; resident memory and the sum of the core's footprints at each block's freeze; wall time from the process's start to the first frame presented and from connect to every wanted chunk held. Counting-allocator tests hold the sim and generation threads to no allocation in steady play; the network runtime's live bytes are a `world` figure, compared run to run, not an assertion (D-NQZOY45L24TQMRQ7). Each slice that draws something adds it to the frame scenario and meets its share there (owner, 2026-12-04).

## Why
60 fps on the 60 Hz screen is what "smooth on the reference machine" means for a first-person game. 720p keeps the measured fill cost and treats a 2013 GPU as the floor, not the showcase. The splits leave headroom because a budget fully spent on rob1 hitches on its worst frame. The server gets a quarter of its tick because hordes and the single-player server's process grow into the rest.

## Consequences
The sim thread's CPU time leaves out the sim's own waits, so the measured run judges them apart from it, each held to none (owner, 2026-12-08, overarching-4 sheet, tick-wait-bound = judge-overruns; `tools/harness/trials.json`): a wait for a chunk load the generation threads have not finished when it falls due (`wait_built`, D-EPAZAW7B2F6GAWUE), counted by `load_overruns`, and a tick skipped, counted by `missed_ticks`. The pump's and the actors' pump's CPU likewise leave out the API thread's waits for the pool's locks (`core/src/workers.rs#Pool`), which nothing holds apart yet (B-JYU2O6CFKXEM5CLF measures them); the frame interval alone shows them. The desk never makes the sim wait (`Desk::serve` takes it with a `try_lock` and replies under that hold); the generation queue's lock when it sends a load has no bound of its own and is caught by `missed_ticks` only when a tick ends a whole period late. Both counters are `world` figures judged on the reference machine, not suite assertions (D-XZPKTZAKR3B25SHE), as both are wall time by nature; the suite holds only the tick's CPU p99, to the tick's period (`server/tests/support/mod.rs#assert_tick_budget`). Terrain held its 7 ms at the 128 m view distance on rob1's Radeon, 4.8 to 5.5 ms p99 from every viewpoint the frame scenario flies, through coarse far meshes and runs that face away (D-ZNEPML7YU2PGJMU4); its cost followed the pages drawn when it was measured, before the client drew runs (L-GD2FKL5WRNUN7H5R). Remeshing left the main thread with the worker job (D-F63WDL4UOI764WSK). The crowd (5.6 ms for 300 against 4) is horde's to close (B-H4A3HQP4RZLBSDJG); shared-world draws up to nine dolls (about 1 ms estimated; measured at slice/avatar's eight-player run). Posing in the client (B-3FGUTOQCAHMLI2S6) and the UI script's p99 (B-XEFJO63PLFZXO4AF) fit the CPU budget today but are watched. The bandwidth numbers are a placeholder until they are set from a stated target connection (B-2A7BOWBMRMBGMAOP); the join numbers hold until a measurement on the reference machine shows one wrong, and a slice that finds one wrong proposes a change here rather than living over it.
