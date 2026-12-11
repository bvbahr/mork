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
- A measured window (view.json's `measure`) cannot hold builders: each edit leaves a chunk to be meshed again, and the window's warm-up starts over whenever the view is not whole. Both parts read the whole visit of the standing frame's ticks, as frame-unsynced does, which in them is mostly the join and the load (Evidence).
- The seven headless players run on the reference machine beside the windowed client, as the crowd's clients do in the world scenario: their CPU is the run's own, not other load.
- Adding parts changes the scenarios' setup (the stamps of its parts), so the store's baselines and anchor no longer match a run with them: the lead pins a new anchor once main carries it.

## Next
frame-eyes' player now builds at a builder's own pitch (-0.1 turns), which keeps it building all visit (45 and 46 builds asked in two software runs); -0.18 did not hold (1 build in one of three judged runs at 4667072eb4): three judged scenarios runs at that code give the perf line again. Then held for the lead: merge, the perf line into slice/avatar, the owner's sheet, a new scenarios anchor.

## Evidence
- Judged runs, with main and test-shape's memory-at-exit line merged in, at 3cd3c10151 as a release bundle, clean, on the reference machine (rob1, as below; other processes at most 1.2 % of its CPU): 20261211T091130Z-scenarios, 20261211T091657Z-scenarios and 20261211T092226Z-scenarios. Each failed on one budget only, the world scenario's viewer join (5.29, 5.37 and 5.29 s of 5 s), not the avatar's. The two new parts, lowest to highest across the three:
  - gpu.p99 ≤ 14 ms: frame-players 8.32–8.58 ms, frame-eyes 7.23–8.32 ms
  - frame.p99 ≤ 8 ms: frame-players 1.50–1.60 ms, frame-eyes 1.60–2.69 ms
  - system.max ≤ 3 ms: frame-players 1.03–1.75 ms, frame-eyes 1.75–1.96 ms; actors-pump p99 0.09–0.10 and 0.11–0.21 ms
  - actors.gpu-share ≤ 4 ms: frame-players 1.82–1.83 ms, frame-eyes 1.98–2.02 ms (the own body included); gpu-actors p99 1.68 and 1.82 ms in every run
  - resident ≤ 2 GiB: frame-players 131–133 MiB, frame-eyes 127–131 MiB; GPU memory not known on radeonsi, so not judged
  - server tick ≤ 8 ms with eight sessions: busy p99 0.84–0.88 ms, 0 missed; the world scenario's worst tick desk p95 6.52–7.29 ms
  - frame interval p99 (not a budget): 13.1–14.2 ms and 14.1–16.0 ms
  - connect-to-playable (not judged in these parts): frame-players 22.2–22.6 s over 711–722 ticks heard (23.7–24.1 s), so 1.5–1.9 s in the world once playable; frame-eyes 18.2–19.4 s over 661 ticks (22.0 s), 2.7–3.8 s in the world
  - builds the server applied: frame-players 58, 76 and 48; frame-eyes 83, 71 and 67; the eyes' own player asked 1 in each run
- First run, before the merge: code measured e566416f36 as a release bundle, clean. Machine: the reference machine, rob1 (i7-6820HQ, 8 threads, governor powersave, balanced profile on AC; Radeon HD 8890M, radeonsi, Mesa 25.0.7; X display :0, compositor off, 1920x1080 at 60.02 Hz, window 1280x720, unsynced). Load: other processes 0.6 % (frame-players) and 0.3 % (frame-eyes) of the machine's CPU, under the 7 % a run may carry; the seven seated players are the run's own (192 and 213 CPU-seconds over 34 and 38 s).
- Run 20261211T084447Z-scenarios (store, verdict broken: frame-unsynced's ticks run gives no resident on this base, as every store run at a base without test-shape's memory-at-exit line). Judged again from its logs with the harness, the window-only KPIs (resident, gpu-memory) left out:
  - gpu.p99 ≤ 14 ms: frame-players 8.45 ms (60 %), frame-eyes 8.19 ms
  - frame.p99 ≤ 8 ms: frame-players 1.38 ms, frame-eyes 2.78 ms (frame-unsynced 2.98 ms is the worst)
  - system.max ≤ 3 ms: frame-players 1.08 ms, frame-eyes 1.95 ms; actors-pump p99 0.10 and 0.18 ms, actors-script p99 2 and 5 µs
  - actors.gpu-share ≤ 4 ms: frame-players 1.82 ms, frame-eyes 1.96 ms (the own body's fill included); gpu-actors p99 1.68 and 1.82 ms
  - server tick ≤ 8 ms with eight sessions: busy p99 0.84 ms (frame-players) and 0.87 ms (frame-eyes), 0 missed; world scenario's tick worst desk p95 6.77 ms (85 %)
  - resident ≤ 2 GiB: about 244 MB at the session's freeze in both parts (the judged figure needs the memory-at-exit line); GPU memory unknown on radeonsi
  - the run's one breach is the world scenario's viewer join 5.26 s of 5 s, not the avatar's (5.50 s at cef9da99 before it)
- What the whole visit holds: the visit listens to its ticks from the join, so its frames span the launch, the join and the 128 m load, and in the two new parts most of them are the load's, with the seven seats loading the same world beside it. At 30 ticks a second:
  - frame-players: 2910 frames over 670 ticks heard (22.3 s), connect-to-playable 20.8 s, so about 1.5 s in the world once playable
  - frame-eyes: 2761 frames over 663 ticks (22.1 s), connect-to-playable 18.4 s, about 3.7 s in the world
  - frame-unsynced, for comparison: 3480 frames over 600 ticks (20.0 s), connect-to-playable 3.1 s, about 16.9 s in the world
  so gpu.p99, frame.p99 and system.max of the new parts are mostly the loading's figures, not those of eight players standing in view.
- Builds the seats made: a seat is stopped, not ended, so its log says no count; the server's do. frame-players: 47 applied (20 breaks, 27 placings), 72 denied (Empty 7, Taken 30, Floating 9, Unseen 26). frame-eyes: 44 applied (22 and 22), 77 denied (Empty 29, Taken 4, Floating 18, Unseen 26). The windowed client of frame-eyes asked one build in its whole visit, 21 s before its shot: looking down at -0.2 turns, its aim found nothing to break or place once its first break had dug the roof at its feet, so its own body struck once.
- The last frame of frame-players shows the three builders' piles at their feet, below the knees: no doll is hidden.
- Shots in /opt/coding/share/mork/drive-calls/2026-12-11-avatar/: other-idle, other-walking, other-airborne, other-running (walkers at f374eff609), other-digging, other-placing (action at e566416f36), first-person-ahead, -down, -walking, -digging, -placing (first-person at e566416f36), first-person-running (at play's pace, looking down at -0.2 turns, first-person at 9d39281e9c), eight-players and eight-players-eyes (the first run's own shots).
- After the merge: `cargo test -p mork-harness` passes; scripts/measure-test.sh exit 0, the eyes' held, missing and ended shots among its cases.

## Harvest
- [ ] process: slice/avatar's perf line — eight animated players on the reference machine at 3cd3c10151, three judged runs (20261211T091130Z, 091657Z and 092226Z-scenarios), within every frame, tick and memory budget of D-CBCY4M2MH23FPM7A, lowest to highest: GPU p99 8.3–8.6 ms of 14, actors' GPU 1.8 ms of 4 (2.0 from the eyes with the own body), main-thread frame p99 1.5–2.7 ms of 8, worst system 1.0–2.0 ms of 3, actors-pump p99 0.09–0.21 ms, server tick busy p99 0.84–0.88 ms of 8, resident 127–133 MiB of 2 GiB, GPU memory not known on radeonsi; no avatar breach (each run's one breach is the world scenario's viewer join, 5.29–5.37 s of 5). Two gaps: the frame figures span the join and the 128 m load, which is most of each visit (1.5–3.8 s of about 22 s in the world once playable), not eight players standing in view; and a join while players are in view is not measured.
- [ ] process: the lead pins a new scenarios anchor once main carries frame-players and frame-eyes, as the setup changed
- [ ] backlog: with seven headless players beside it the windowed client's frame interval p99 is 13–16 ms against 6.8 ms in frame-unsynced, though its own CPU frame and GPU stay low: the seats share the reference machine's CPU, so the parts' felt cadence is pessimistic; seats on another host would measure the client alone
- [ ] backlog: a measured window that tolerates edits (the view whole but for the chunks an edit touched), so that a part with builders reads its frames in the world, not across its join and load
- [ ] learning: a measured window never opens while players build, as each edit leaves the view not whole; reading the whole visit instead is a stand-in that weighs the load far more than the world, not the window's equal
- [ ] backlog: frame-eyes' own player builds once, as at -0.2 turns its aim finds nothing once it has dug at its feet; its own body's strike is barely in the frames

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 frame-players and frame-eyes measured on the reference machine: within every budget; shots taken
- 2026-12-11 review: seats checked before they are stopped, eyes shots tested, a running shot from the eyes
- 2026-12-11 main merged in with test-shape; three judged scenarios runs give the perf line with its spread
- 2026-12-11 re-check: frame-eyes' pitch -0.18, so its own body strikes and builds all visit; build beats at 30 ticks
- 2026-12-11 first-person.sh shoots the steepest look play allows and a jump, for the owner's sheet
- 2026-12-11 -0.18 turns built once in one of three judged runs: frame-eyes builds at a builder's own pitch instead
