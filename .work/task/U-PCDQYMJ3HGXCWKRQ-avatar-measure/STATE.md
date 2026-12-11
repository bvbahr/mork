---
phase: finalize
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
In: the eight players' frame as two drawn parts of the measured scenarios (frame-players: all eight dolls in view; frame-eyes: from one player's eyes as it builds, its striking arm in view), as content sets and scenario steps; a measured scenarios run on the reference machine judged against D-CBCY4M2MH23FPM7A; the slice's perf line; shots of first person and of another player in each state.
Out: fixing a breach the run finds (a backlog item, or the owner's call on a budget); the owner's sheet (the lead's).

## Context & constraints
- On main the measured frame parts drew no player: frame-unsynced flies the base set with three crowd actors, and the world scenario holds the server's tick with eight players (seven crowd clients and a viewer) but draws nothing. The frame with players in view is new here.
- The players' seats reuse walkers.jsonnet's flat roof and frames.sh's seated headless players, generalised from one watched player to a list (frames_seats); a run from the eyes reuses --eyes (frames_eyes).
- A measured window (view.json's `measure`) cannot hold builders: each edit leaves a chunk to be meshed again, and the window's warm-up starts over whenever the view is not whole. Both parts read the whole visit of the standing frame's ticks, as frame-unsynced does, which in them is mostly the join and the load (Evidence).
- The visit ends at the later of its ticks and playable (client/src/visit.c), and both parts hear their 600 ticks before they are playable, so the standing ticks buy no time in the world: the frames once playable are only a remainder, and more ticks would not lengthen it.
- The seven headless players run on the reference machine beside the windowed client, as the crowd's clients do in the world scenario: their CPU is the run's own, not other load.
- Adding parts changes the scenarios' setup (the stamps of its parts), so the store's baselines and anchor no longer match a run with them: the lead pins a new anchor once main carries it.

## Next

## Evidence
- Final judged runs at e203c65394 (frame-eyes' player at a builder's own pitch), as a release bundle, clean, on the reference machine (other processes at most 1.3 % of its CPU): 20261211T095723Z-scenarios, 20261211T100301Z-scenarios and 20261211T100826Z-scenarios. Each failed on one budget only, the world scenario's viewer join (5.44, 5.37 and 5.46 s of 5 s), not the avatar's. The figures span each part's whole visit, so the p99s bound the bulk of its frames, not their tail. The two new parts, lowest to highest across the three:
  - frames counted: frame-players 3111, 2869 and 3103; frame-eyes 2892, 2847 and 2996
  - gpu.p99 ≤ 14 ms: frame-players 8.45–8.58 ms, frame-eyes 7.17–7.74 ms
  - frame.p99 ≤ 8 ms: frame-players 1.46–1.62 ms, frame-eyes 1.41–1.50 ms
  - system.max ≤ 3 ms: frame-players 1.03–2.20 ms, frame-eyes 0.88–1.23 ms; actors-pump p99 0.09–0.10 and 0.10 ms
  - actors.gpu-share ≤ 4 ms: frame-players 1.80–1.84 ms, frame-eyes 1.80–1.86 ms (the own arm included)
  - resident ≤ 2 GiB: frame-players 129–131 MiB, frame-eyes 128–131 MiB; GPU memory not known on radeonsi, so not judged
  - server tick ≤ 8 ms with eight sessions: busy p99 0.82–0.88 ms (frame-players) and 0.78–0.87 ms (frame-eyes), 0 missed; the world scenario's worst tick desk p95 6.94–7.44 ms
  - frame interval p99 (not a budget): 13.7–14.1 ms and 13.3–13.4 ms
  - connect-to-playable (not judged in these parts, whose join loads 128 m beside seven other players' joins; the 5 s budget is judged on the world scenario's viewer): frame-players 20.7–22.4 s over 666–718 ticks heard (22.2–23.9 s), frame-eyes 18.8–19.4 s over 608–620 ticks (20.3–20.7 s); so roughly 1.5 s and 1.1–1.7 s in the world once playable, approximate as the ticks count from the join and the mark from the connect
  - builds the server applied: frame-players 89, 26 and 71; frame-eyes 114, 120 and 100, of which its own player asked 44, 46 and 45, the last about 0.2 s before its shot
  - frame-unsynced, the existing part, kept within: system.max 2.09–2.46 ms
- Runs before, at 4667072eb4 with frame-eyes at -0.18 turns (20261211T093737Z, 094305Z and 094826Z-scenarios): within every avatar budget, GPU p99 8.13–8.70 ms, frame.p99 1.26–3.01 ms, system.max 0.97–2.12 ms, actors' GPU 1.79–1.95 ms; but the eyes' own player asked 42, 1 and 42 builds, so -0.18 does not keep it building. 093737Z also broke frame-unsynced.system.max at 3.54 ms, its terrain-upload, not a system the avatar touches. Runs at 3cd3c10151 (frame-eyes at -0.2, its own player building once in each): 20261211T091130Z, 091657Z and 092226Z-scenarios, within every avatar budget.
- The spread between runs of the same code: frame-eyes frame.p99 and frame-players system.max each varied about 1.7× across the runs above, so a comparison with a single baseline run may flag them without a change.
- First run, at e566416f36 before main and test-shape were merged: machine, the reference machine (i7-6820HQ, 8 threads, governor powersave, balanced profile on AC; Radeon HD 8890M, radeonsi, Mesa 25.0.7; X display :0, compositor off, 1920x1080 at 60.02 Hz, window 1280x720, unsynced). Load: other processes 0.6 % and 0.3 % of the machine's CPU, under the 7 % a run may carry; the seven seated players are the run's own (192 and 213 CPU-seconds over 34 and 38 s). Run 20261211T084447Z-scenarios, store verdict broken (no resident from frame-unsynced's ticks run before test-shape's memory-at-exit line), judged again from its logs within every budget.
- What the whole visit holds: the visit listens from the join, so its frames span the launch, the join and the 128 m load, and in the two new parts most of them are the load's, with the seven seats loading the same world beside it; frame-unsynced, for comparison, has about 16.9 s in the world of 20.0 s. So gpu.p99, frame.p99 and system.max of the new parts are mostly the loading's figures; no run split the loading frames from the standing ones, so how the standing frames' tail compares is not known.
- Builds the seats made: a seat is stopped, not ended, so its log says no count; the server's `builds:` line does.
- frame-eyes' pitch: at -0.2 turns its player built once in each of 3 runs; at -0.18 it built 42, 1 and 42 times; at a builder's own -0.1 it builds all visit (44, 46 and 45 asked in the three runs, 45 and 46 in two software runs). That a steeper aim goes down the hole of a break past the player's reach is inferred, not shown. Its frames hold the striking arm, not the feet.
- The build beats: an earlier draft's builders at a build every 7 to 13 ticks ran without the client's connect-to-near-meshed mark ever coming; at the beats frame-players.sh gives, it comes in every run.
- The last frame of frame-players shows the three builders' piles at their feet, below the knees: no doll is hidden.
- Shots in /opt/coding/share/mork/drive-calls/2026-12-11-avatar/: other-idle, other-walking, other-airborne, other-running (walkers at f374eff609), other-digging, other-placing (action at e566416f36), first-person-ahead, -down, -walking, -digging, -placing (first-person at e566416f36), first-person-running (9d39281e9c), first-person-steepest (-0.24 turns, play's limit) and first-person-airborne (a jump, -0.2) at 4667072eb4, eight-players and eight-players-eyes (100826Z's own shots), eight-players-eyes-striking (a software run at e203c65394, the arm mid-strike).
- The seat-left path (frames_seats_left_why, a seat that leaves before the shots) was read, not exercised: no run had a seat leave.
- `env -u MORK_OUT mise run check` passes (24 s of 60) and `mise run test` passes (102 s of 120, on the loaded build host), at the final commit; `cargo test -p mork-harness` passes and scripts/measure-test.sh exits 0, the eyes' held, missing and ended shots among its cases.

## Harvest
- [x] process: slice/avatar's perf line — eight animated players on the reference machine at e203c65394, three judged runs (20261211T095723Z, 100301Z and 100826Z-scenarios, 2847–3111 frames each part): the typical frame with eight in view is within every frame, tick and memory budget of D-CBCY4M2MH23FPM7A, lowest to highest across both parts: GPU p99 7.2–8.6 ms of 14, actors' GPU 1.8–1.9 ms of 4 (the own striking arm included), main-thread frame p99 1.4–1.6 ms of 8, worst system 0.9–2.2 ms of 3, actors-pump p99 0.09–0.10 ms, server tick busy p99 0.78–0.88 ms of 8 (world scenario desk p95 6.9–7.4 ms), resident 128–131 MiB of 2 GiB, GPU memory not known on radeonsi; no avatar breach (each run's one breach is the world scenario's viewer join, 5.37–5.46 s of 5). The parts' own connect-to-playable, 18.8–22.4 s, is not judged: it is a 128 m load beside seven other joins, and the join budget is the world scenario's. Gaps: the p99s span each whole visit, mostly the join and load, bounding the bulk of the frames, not the tail of eight players standing in view (about 1–2 s in the world once playable); a join while players are in view is not measured; the own body in the eyes' frames is the striking arm, not the feet. → slice/avatar's Evidence
- [x] process: the lead pins a new scenarios anchor once main carries frame-players and frame-eyes, as the setup changed; frame-eyes frame.p99 and frame-players system.max each vary about 1.7× between runs, so a baseline comparison may flag them → a note in slice/test-shape's Log, whose step 6 pins the anchor
- [x] perf: the avatar parts' frames once playable are a remainder of about 1–2 s, as the visit ends at the later of its ticks and playable; their figures are the join and load's, not eight players standing in view → a stated gap, accepted by the owner (frames = accept-gaps), carried by slice/avatar's perf line and B-DA4DK4U6PXFMSSZW
- [x] backlog (perf): with seven headless players beside it the windowed client's frame interval p99 is 13–16 ms against 6.8 ms in frame-unsynced, though its own CPU frame and GPU stay low: the seats share the reference machine's CPU, so the parts' felt cadence is pessimistic; seats on another host would measure the client alone → B-N76FUYA3BOUDAMV3
- [x] backlog (perf): a measured window that tolerates edits (the view whole but for the chunks an edit touched), so that a part with builders reads its frames in the world, not across its join and load → B-DA4DK4U6PXFMSSZW
- [x] learning: a measured window never opens while players build, as each edit leaves the view not whole; reading the whole visit instead is a stand-in that weighs the load far more than the world, not the window's equal → L-IB7KYENKBAM3YMSW
- [x] backlog (perf): the frame while a player joins with others in view is not measured: both parts' windowed client joins first and the seats load beside it, so no run judges a join into a scene of drawn players → B-6PXRH67DW35AI4PP
- [x] learning: a builder looking down steeper than dig.c's -0.1 turns may stop building once it has dug through: at -0.2 turns it built once in each of 3 runs, at -0.18 it built 42, 1 and 42 times → L-UAXDMTRPDSF3CJYD

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 frame-players and frame-eyes measured on the reference machine: within every budget; shots taken
- 2026-12-11 review: seats checked before they are stopped, eyes shots tested, a running shot from the eyes
- 2026-12-11 main merged in with test-shape; three judged scenarios runs give the perf line with its spread
- 2026-12-11 re-check: frame-eyes' pitch -0.18, so its own body strikes and builds all visit; build beats at 30 ticks
- 2026-12-11 first-person.sh shoots the steepest look play allows and a jump, for the owner's sheet
- 2026-12-11 -0.18 turns built once in one of three judged runs: frame-eyes builds at a builder's own pitch instead
- 2026-12-11 three judged runs at the builder's pitch give the final perf line; the eyes shot re-taken
- 2026-12-11 owner (sheet avatar, shots): right — good enough; we'll iterate more in later/new milestones
- 2026-12-11 owner (sheet avatar, walk-down): accept — it's how it should be.
- 2026-12-11 owner (sheet avatar, feel): in-play-later
- 2026-12-11 the owner's shots answer settles this task's third criterion and slice/avatar's fifth (shots judged by the owner); walk-down's settles the own body's band under the third (full body seen); feel holds the slice open as the owner's call, not a criterion; only the sheet's frames question (the fourth criterion) remains open
- 2026-12-11 drive: merged after pi review and two re-checks; check passed, test passed (83 s, unmeasured); held on the frames question
- 2026-12-11 owner (sheet avatar, frames): accept-gaps
- 2026-12-11 the owner's frames answer settles this task's first criterion and slice/avatar's fourth: eight animated players hold the budgets, with the perf line's gaps stated (the figures span the whole visit, mostly the join and load; a join with players in view is not measured)
- 2026-12-11 phase execute → finalize
