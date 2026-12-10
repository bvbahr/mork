# Review: slice/perf-hud, task 3's fixes and task 4

No Must. Five Should, the rest Nits. Nothing was built or run; line numbers are the branch worktree's where I read the file, otherwise by symbol.

## 1. Verify of ph3

| # | Verdict | Where |
|---|---|---|
| V1 | fixed | `capi/src/timings.rs` `a_duration_is_taken_once_its_count_is_and_its_micros_wait_for_it`: a count of 0 returns `None` and stores nothing, then the micros are taken once |
| T1 | fixed | `scripts/window-play.sh:107-114`. The header's field i is a row's field i (`columns: start-us capture …` against `whole <start> <capture> …`, `timings.rs:629,641`), so the awk reads the right column |
| T2 | fixed | `client/src/platform.c` `resident_bytes`: `open`/`read` into `text[STATM_CAPACITY]`, NUL in bounds, `strtoull` end checked; cost is in STATE's perf line |
| V2 | not for the branch | STATE log: the lead accepts at the merge |
| nit: realloc at full size | fixed | `HEAP_COLUMNS` doc, `timings.rs:39-42` |
| nit: "uncontended" | fixed | STATE perf line, DESIGN Cost |
| nit: Ok when no row is under way | fixed (documented) | `ffi.rs:1445-1447`, `FrameRing::note_resident` |
| nit: resident 0 after a clear | fixed | `ffi.rs:1445`, `FrameRow::resident_bytes` doc, DESIGN |
| nit: `window_ms` 0 | was bounded already | `core/src/content/client.rs:384` |
| nit: size test cites DESIGN | fixed | now cites `state::footprint` |
| nit: boundary bench not re-taken | fixed | STATE: 61/79 ns |
| nit: `HeapTaken::swap` | fixed | load and store; it is still named `swap` |
| nit: "the process's heap" | fixed | `capi/src/lib.rs`, `FrameRow`, `heap/src/lib.rs` |
| nit: overlong lines | partly | `scripts/world.sh:9-10` moved the overflow down a line again ("scenarios print … by its name, it"); STATE and `test-support` are fixed |
| nit: `static HEAP` never seen by clippy | not addressed | `capi/src/lib.rs:21`; not mentioned in the STATE log either |
| ph2 N7 (DESIGN's three lines) | fixed | rewrapped in this diff |

## 2. Task 4

### Should

- **S1. The levels are the worker's, written into DESIGN and PLAN as the owner's.**
  - The owner's answer (STATE log, 2026-12-10) is three levels: state lines and figures, figures alone, nothing. The layout answer is "compact lines for play, the table for a closer look".
  - The branch adds a fourth level (state lines with the table), reads "figures alone" as the compact lines, and edits DESIGN "The toggle" and PLAN task 4, which is still headed "as the owner picked them".
  - The reading is defensible, since the owner's answer gave the table no place in the cycle. The other natural reading is that "figures alone" is the table.
  - This is an owner-only call (visuals). Put both readings on criterion 4's sheet with the shots, and mark the Harvest `decision:` line as pending that answer.
  - The scripted start at state lines alone matches the owner's "scripted runs keep today's text": main has no `frames` line, so nothing moves.
- **S2. The table level overflows the default window, and that is deferred.**
  - STATE's Harvest has it as a backlog line: the table beside the state lines and a long visit log runs past a 720-line window.
  - It is a level reachable with one key in play, and the one S1 questions. Fix it in this task (the log yields, or the table stands alone) or let the owner's answer to S1 remove it.
- **S3. "No two controls share a key" is not true of the walking keys.**
  - `validate_keys` (`core/src/content/client.rs:278-297`) checks the kit slots, `debug_text_key` and `profile_key` against each other only.
  - W, A, S, D, the arrows and space are fixed in `client/src/window_main.c:412-420`. `debug_text_key: "W"` loads, and `event` (`:704-711`) returns before `walk_event`, so walking forward is gone.
  - Either refuse the names the walk holds, with a test that the two lists agree, or narrow the claim in DESIGN, the Harvest decision and `validate_keys`' doc to "the controls content binds" and add a backlog item for walking keys as content.
- **S4. Nothing tests the cadence or the drawing.**
  - `figures_test.c` covers the formatting and the level functions well. `debug_text_step` (due, `made_ns`, hidden levels skipping the walk) and `draw_text`'s choice of blocks are seen only in hand-taken shots.
  - Breaking the cadence so the figures are remade every frame, or never, fails no test. The always-on cost claim rests on it.
  - A small pure function for "is it due" in `figures.c` with a unit test would pin it.
- **S5. The level shots are not reviewable evidence.**
  - STATE cites `/scratch/agent1/U-GEEC7FCEUHFLLWEH-shots/`, a bare host path. AGENTS.md wants shots linked through dert, and criterion 4 needs them on a sheet.

### Nits

- **`figures.c` bounds:** no findings on memory safety.
  - `add` stops at `FIGURE_LINES`; `append` is `vsnprintf` into `FIGURE_LINE_BYTES - used`.
  - `append` indexes `count - 1`, so it relies on an `add` before it (true at every call). If `add` was refused at capacity it would extend the wrong line.
  - `FIGURE_LINES` is 24 and its comment says "the table's", which is 20.
- **Unused API fields:** `MorkRecentHeap::bytes_worst` and `::frames` are computed, exported and tested, but `figures.c` reads neither. Show them or drop them.
- **C API:** no findings. `mork_core_recent_heap` is null-checked before `enter`; null `out` and a dead handle are tested (`c_api.rs:1911-1927`). `MorkRecent::durations` is appended and the generated header changes the digest. `FIGURES` is 17, within `recent_frames`' `MORK_TIMINGS` limit.
- **Allocation:** none per frame. `FigureWindow` is on the stack, `FigureLines` is static in `app.debug`, and the lines are made in the same frame the key changed the level, so no stale shape is drawn.
- **Profile line:** `PROFILE_LINE_BYTES` is 1056 but `screen_text_line` cuts at 512 (`screen_text.h:16`). A failure's `why` may hold newlines.
- **Compact worst list:** it ranks nested timings side by side (`ui` with `ui script`, `actors pump` with `actors script`), so one cost can take two of the four places.
- **Content bounds:** `redraw_ms` may exceed `profiling.window_ms`, and then the resident change always reads 0.
- **Untested formatting:** `bytes_text`'s B, GiB and negative branches, and a non-zero `resident_change`.
- **Content holds the values:** fine for keys, start levels, cadence and the profile's showing. `WORST_NAMED = 4` is layout and can stay in C.
- **`figures_test.c:10`:** "as the owner's mockups had it" points at nothing durable.
- **`MorkDebugLevel` doc:** "Codes are appended, never renumbered" is at odds with the digest and "owes no backwards compatibility". Drop it unless other enums say the same.

## 3. Records

- **Stale:** STATE's task 3 perf line says the resident read is "once a window in the `frame` timing". Since task 4 it is at the text's cadence (250 ms in the base set), four times as often. DESIGN's Cost section has it right.
- **Overlong:** PLAN.md:52 (new), `scripts/world.sh:10`.
- **No findings:** README's debug text paragraph, the `keys.rs` module doc, the removal of DESIGN's "until task 4" claims, and the STATE Next and log entries.
- Harvest's two `decision:` lines are for the lead on main; see S1 and S3 for their wording.

## Not checked

- Whether `frames_run frame <set>` (`scripts/frame.sh:14`) reports a `figures-shown` round under the standing run's name and gates. If so, it could be read as the standing frame run's history.
- Whether the deploy bundle carries the two new sets.
- The Windows build of `figures.c`, and the headless client linking it.
- `client/src/display_line_test.c` and the other scripted shots being unmoved: taken from the code, not from a run.
