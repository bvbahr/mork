**Review: slice/night step 5, task/check (U-FBJNSHRLHO5E46EF)** — read-only; nothing was built or run.

## Must

1. **The check's storage breaks the cornerstone D-PSG42SGCEEZ762OS without a ruling.** `capi/src/state.rs:773` (`LightCheck::new`) and `core/src/replica/check.rs` (`LightCheck::new`, ~l.107) put the order, the `LightVolume`, the `ActorBox` and the grids on the heap at init.
   - DESIGN l.467-468 and PLAN l.144 put them in the process block; `state.rs:656 footprint()` ignores `check_pixels`, so D-CBCY's budget never sees them.
   - The Harvest's reason ("only check runs pay for it") does not hold: a footprint sized by `check_pixels` is also 0 for normal runs.
   - `LightCheck::bytes` is called nowhere and leaves out the volume and the box.
   - Either move it into the block and assert it in the footprint test, or get the owner's ruling before merge. A change to a cornerstone is not a Harvest item.

2. **Criterion 5 ("the standing frame run unchanged") is unmet.** `terrain.c:245/257` and `actors_render.c:84` add a scalar `pow` per terrain and actor fragment in every run. STATE's evidence says "unmeasured". task/day measured about 0.5 ms p99 for a comparable terrain change. Run the standing frame run on the reference machine (`mise run deploy`) and cite it.

3. **A run can pass having judged nothing.** `window_main.c:762-772` fails only on `darker > 0`, and `frames.sh:321-326` only counts `check:` lines against shots.
   - A viewpoint with `judged == 0`, or with everything in `outside`/`skipped`, passes.
   - A glow run with `lit == 0` passes without having tested the glowstick.
   - Nothing shows that any actor pixel was judged.
   - Fix: fail on `outside > 0` (a settled frame draws no chunk that is not held), require `judged > 0` per run, require `lit > 0` for the lit sets, and bound or at least gate the skipped share. A separate actor count would be best.

4. **Criterion 1 is unevidenced and overclaimed.** STATE says "CI's GPU job not yet run". It also says "every shot of CI's GPU job", but `ci.yml` leaves crowd, pitch, walkers, action and first-person as plain runs. Make them check runs or reword the criterion to "every sky and glow shot".

## Should

5. **`settled()` now runs on every pump of every client.** `state.rs` pump (~l.1507) calls `replica.rs:1093-1101 is_at_rest`, which scans all columns exactly when at rest (the steady state), plus all light slots. It was test-only before. Keep a count of pending columns, or state and measure the cost; the perf evidence names only the `pow`.

6. **The Harvest has no `perf:` line** (AGENTS, "Performance is accounted for in every unit"). Add one covering the `pow`, the pump scan and the 60–143 ms per shot.

7. **DESIGN is no longer true in several places.**
   - l.500 says `MorkResult_NotConnected`; the code and tests return `BadState`, and `NotConnected` does not appear in `state.rs`.
   - l.471 puts the check's target in `terrain.c`; it is in `world_target.c`.
   - `CHECK_SETTLE_FRAMES` is now `camera.check_settle_frames`.
   - l.41 still calls the GPU check backlog.
   - "Brightest channel of its lit colour" is now the light factor, not the lit colour.

8. **What the check proves is narrower than the records say.** It reads the MRT value, not colour 0. A darkening in `albedo*(open*face)`, in `fade`, in the blit or in the driver's colour path passes. `light_check.h:13` ("whatever it computes beside it") and the deleted backlog item's "a driver that darkens" overstate it. `--check-darken` scales inside `checked_light`, so it proves the plumbing, not that claim. Say so in the Harvest decision and the header.

9. **The oracle trusts the client for the curve.** `MorkLightFrame.light_exponent` comes from the judged side, and a larger exponent raises `drawn_level` and hides darkness. `drawn_level` also uses `MAX_LIGHT` where the shader uses `curve.z` (the view's `max_light`). The core should take both from its own content, or assert they are equal.

10. **`darkened.sh:23` suppresses errexit.** `(frames_run …) || status=$?` turns off `set -e` for the whole subshell, so `frames_run` runs on past failures it relies on. Only the grep rescues the verdict. Run it as `bash -c`, or capture with `set +e; ( … ); status=$?`.

11. **A failed carried flood is reported as "never settled".** `check.rs flood_carried` false returns an unsettled default, so the client waits 120 frames and prints the wrong cause. Give it a field or result of its own.

12. **The epoch is raised inside the lights module.** `lights.rs:419/433` (`light_chunk_changed`, `light_column_changed`) call `unsettle()`, so a chunk change counts only because it happens to call a lights hook. Raise it in `touch`, the let-go path (`replica.rs:868`) and the column path, where the change is.

13. **The backlog file is deleted on the branch.** AGENTS has the lead edit the backlog on main. Confirm that the promotion did this, not the branch.

## Nit

- `world_target.h` `checked` is written and never read; three flags (`options.check_light`, `LightCheckShading.on`, `target->checked`) carry one fact.
- `world_target.c:92` checks the image's state but not `check_attachment`'s.
- `light_check.c` `read_image` does not check `glReadPixels` for an error; on failure the malloc'd buffer is judged uninitialised.
- `content/view.rs` accepts `check_settle_frames` 0, which fails any viewpoint not settled on its first frame; require at least 1.
- `window_main.c:1185` says "outside the frame's timings", but `MorkTiming_Frame` closes after `take_shots`.
- `MorkView.settled` shares `settle_epoch`'s doc comment (`state.rs:585-589`); give it its own.
- "Never settled" goes to stdout and "could not be judged" to stderr (`window_main.c:757-761`).
- `actors_scene.c:67` and the `ci.yml` comment line run past the line width.
- `c_api.rs` doc points at `core/src/replica.rs` for the judging; the oracle is in `replica/check.rs`.
- No shot sits between phases, where a mixed sky hue below full value would test the hue path; add one or put it on the backlog.

## Checked and sound

- The camera stays at the ended viewpoint while kept (`camera.c`).
- No third pipeline draws in the world pass.
- Uploads complete within the frame, so a settled view is what was drawn.
- The actors' pump after the view moves the epoch, so that frame is not judged.
- `game_ms` cannot overflow on a caller's tick.
- The FFI null and count contract matches its tests.
- The readback follows `shot.c`, including for the Windows build.
