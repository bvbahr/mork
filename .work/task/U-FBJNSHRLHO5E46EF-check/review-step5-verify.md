Read-only verify of `fix.patch` against `review.md`; nothing was built or run.

**Must**
- **M1 fixed.** Storage is laid in the process block: `LightCheck::in_arena` (`core/src/replica/check.rs:111`), generic `Store` buffers (`core/src/world/light.rs:105`), `check_place`/`footprint()` (`capi/src/state.rs:673-683`), placed at init (`state.rs:774-779`). The footprint is asserted in `capi/tests/c_api.rs:1296`.
- **M2 not fixed, pending as ruled.** STATE's Next names the compositor blocker; criterion 5 stays unmet until that run exists.
- **M3 fixed.** `check_failure` (`client/src/window_main.c:732`) fails a frame with no pixel judged, over 10 % skipped, or any outside. Per-set needs are in `scripts/frames.sh:329`, `glow.sh:26`, `sky.sh:19`. The enclosed sky sets carry no set-level need, by design.
- **M4 half fixed.** The criterion is reworded (`STATE.md:9`); CI's GPU evidence is still missing and is deferred to main's push CI, which means merging before criterion 1 is evidenced. That is the lead's call.

**Should**
- **S5 fixed.** `pending_columns` counter at `core/src/replica.rs:682`, changed at `1024`, `1078`, `1222`, with a debug assert at `1101`.
- **S6 fixed.** The `perf:` line is in STATE's Harvest.
- **S7 fixed.** All five DESIGN places are corrected (l.41, 409, 430, 473, 503).
- **S8 fixed.** `client/src/light_check.h:13-17`, the Harvest decision and DESIGN Part 5 now state the narrower claim.
- **S9 fixed, with a caveat.** The exponent is gone from `MorkLightFrame` and taken at init (`state.rs:136`, `151`, `778`). `max_light` is the core's `MAX_LIGHT` (`capi/src/settings.rs:326`). The caveat: the exponent is still the client's word, passed once in `MorkConfig` from `settings->view` (`client/src/launch.c:396`), not read by the core from its own content. Check that against the ruling's wording.
- **S10 fixed.** `scripts/darkened.sh:23-29`.
- **S11 fixed.** `unheld_carrier` (`check.rs:66`, `192`) is reported at `window_main.c:785`; the client still waits out the settle frames first, which is reasonable.
- **S12 fixed.** `unsettle()` is raised in `replica.rs:872` (let go), `1586` (`touch`) and `1763` (column), and removed from `lights.rs:418`, `431`.
- **S13 fixed.** The patch re-adds the backlog file; its deletion is left to the lead on main.

**Nits**
All are fixed. `check_settle_frames` 0 was already refused: `within` is `1..=most` (`core/src/content/mod.rs:226`). The dusk shot is a Harvest backlog item.

**The "towards the eye" fix (`front_chunk`, `check.rs:154`)**
- The direction is right: the open voxel a side shows is always on the eye's side.
- `judge` is untouched and still uses the true point, so only the held-or-not sort changes.
- Weakness: the 0.005-voxel shift is along the ray, not along the face's normal. At a grazing view its pull off the face shrinks to 0.005·d/L (d the eye's distance from the face's plane, L the range). For far, shallow faces that falls to about the size of the float error.
- The unit test (`check.rs:361`) covers head-on rays only.

**New**
- **Should:** with M3, `outside > 0` now fails the run, so the grazing residue above becomes a possible flaky failure. Either shift along the near axis (choose the chunk by the sign of `seen[axis]` when the point is within `EDGE_MARGIN` of a chunk face), or add a grazing case to the test that shows the margin holds.
- **Nit:** `LightCheck::bytes` measures by heap-allocating and filling the whole storage (`Arena::measure`), once in `footprint()` and twice more in init; check runs only.
- **Nit:** `check: Option<(LightCheck, f32)>` (`state.rs:659`) is a tuple where a named struct would read better.
- No new Must.
