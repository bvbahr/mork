---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - A frame run on the reference machine with eight animated players in view (walking, striking, building) records actors CPU and GPU and the own body's fill, judged against D-CBCY4M2MH23FPM7A's frame and tick budgets, with machine, load and code recorded (D-RD4M4XKIL3AKTVZI)
  - The avatar slice's perf line written from it, with any breach named
  - Shots of first person and of another player in each state on the dert shelf for the owner's sheet
---

# task/avatar-measure

## Purpose
Eight animated players held to the frame and tick budgets on the reference machine (avatar's criterion 4), with shots and feel for the owner's criterion 5

## Scope
In: the eight players' frame as two drawn parts of the measured scenarios (frame-players: all eight dolls in view; frame-eyes: from one player's eyes looking down at its own body), as content sets and scenario steps; a measured scenarios run on the reference machine judged against D-CBCY4M2MH23FPM7A; the slice's perf line; shots of first person and of another player in each state.
Out: fixing a breach the run finds (a backlog item, or the owner's call on a budget); the owner's sheet (the lead's).

## Context & constraints
- On main the measured frame parts drew no player: frame-unsynced flies the base set with three crowd actors, and the world scenario holds the server's tick with eight players (seven crowd clients and a viewer) but draws nothing. The frame with players in view is new here.
- The players' seats reuse walkers.jsonnet's flat roof and frames.sh's seated headless players, generalised from one watched player to a list (frames_seats); a run from the eyes reuses --eyes (frames_eyes).
- A measured window (view.json's `measure`) cannot hold builders: each edit leaves a chunk to be meshed again, and the window's warm-up starts over whenever the view is not whole. Both parts read the whole visit of the standing frame's ticks, as frame-unsynced does.
- The seven headless players run on the reference machine beside the windowed client, as the crowd's clients do in the world scenario: their CPU is the run's own, not other load.
- Adding parts changes the scenarios' setup (the stamps of its parts), so the store's baselines and anchor no longer match a run with them: the lead pins a new anchor once main carries it.

## Next
Held for the lead: merge, the slice's perf line (below) into slice/avatar, the owner's sheet from the shots, and a new scenarios anchor once main carries the parts.

## Evidence
- Code measured: e566416f36 as a release bundle, clean. Machine: rob1 (i7-6820HQ, 8 threads, governor powersave, balanced profile on AC; Radeon HD 8890M, radeonsi, Mesa 25.0.7; X display :0, compositor off, 1920x1080 at 60.02 Hz, window 1280x720, unsynced). Load: other processes 0.6 % (frame-players) and 0.3 % (frame-eyes) of the machine's CPU, under the 7 % a run may carry; the seven seated players are the run's own (192 and 213 CPU-seconds over 34 and 38 s).
- Run 20261211T084447Z-scenarios (store, verdict broken: frame-unsynced's ticks run gives no resident on this base, as every store run at a base without test-shape's memory-at-exit line). Judged again from its logs with the harness, the window-only KPIs (resident, gpu-memory) left out:
  - gpu.p99 ≤ 14 ms: frame-players 8.45 ms (60 %), frame-eyes 8.19 ms
  - frame.p99 ≤ 8 ms: frame-players 1.38 ms, frame-eyes 2.78 ms (frame-unsynced 2.98 ms is the worst)
  - system.max ≤ 3 ms: frame-players 1.08 ms, frame-eyes 1.95 ms; actors-pump p99 0.10 and 0.18 ms, actors-script p99 2 and 5 µs
  - actors.gpu-share ≤ 4 ms: frame-players 1.82 ms, frame-eyes 1.96 ms (the own body's fill included); gpu-actors p99 1.68 and 1.82 ms
  - server tick ≤ 8 ms with eight sessions: busy p99 0.84 ms (frame-players) and 0.87 ms (frame-eyes), 0 missed; world scenario's tick worst desk p95 6.77 ms (85 %)
  - resident ≤ 2 GiB: about 244 MB at the session's freeze in both parts (the judged figure needs the memory-at-exit line); GPU memory unknown on radeonsi
  - the run's one breach is the world scenario's viewer join 5.26 s of 5 s, not the avatar's (5.50 s at cef9da99 before it)
- Shots in /opt/coding/share/mork/drive-calls/2026-12-11-avatar/: other-idle, other-walking, other-airborne (walkers at f374eff609), other-digging, other-placing (action at e566416f36), first-person-ahead, -down, -walking, -digging, -placing (first-person at e566416f36), eight-players and eight-players-eyes (the run's own shots).
- `env -u MORK_OUT mise run check` exit 0 (38 s of 60); `mise run test` exit 0 (85 s of 120); `cargo test -p mork-harness` passes.

## Harvest
- [ ] process: slice/avatar's perf line — eight animated players in view on rob1 at e566416f36 (run 20261211T084447Z-scenarios) within every frame and tick budget of D-CBCY4M2MH23FPM7A: GPU p99 8.4 ms of 14, actors' GPU 1.8 ms of 4 (2.0 from the eyes with the own body), main-thread frame p99 1.4 ms of 8 (2.8 from the eyes), worst system 1.9 ms of 3, actors-pump p99 0.18 ms, server tick busy p99 0.87 ms of 8; no avatar breach
- [ ] process: the lead pins a new scenarios anchor once main carries frame-players and frame-eyes, as the setup changed
- [ ] backlog: with seven headless players beside it the windowed client's frame interval p99 is 14–15 ms against 6.8 ms in frame-unsynced, though its own CPU frame and GPU stay low: the seats share the reference machine's CPU, so the parts' felt cadence is pessimistic; seats on another host would measure the client alone
- [ ] learning: a measured window never opens while players build, as each edit leaves the view not whole; a part with builders reads its whole visit instead

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 frame-players and frame-eyes measured on rob1: within every budget; shots taken
