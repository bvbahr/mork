# Overarching review 40 (2026-12-11), range 1b5fd1c1..4248e14e

Scope:
- the counted merges task/sector-cull (840e3908), task/devtools-tracer's client half (e3a5f371) and slice/terrain-cull's finalize (347d698f, which changes one code comment), then the slice's close;
- task/review-39-fixes (9a1052d6), not counted;
- the records-only merges of task/cull-judged (de48ede2) and slice/limits' reference trials (069f0f1c), with the limits put on the owner's sheet (6f17751f);
- task/pump-live opened (6a91f9ff);
- the records around them, D-DHZVLWI4XB3733HL and D-WVI7RZ4E2DOVIKAN among them.

The review ran through pi (anthropic/claude-fable-5-2) on a brief that carried the range as files: the log with its stats, the code diff, the records diff (less review 39's report and its suite files), PILLARS.md, AGENTS.md, the six cornerstones, review 39's report and both suite runs below. pi read all of these in full, skimming only the closed units' deleted documents. It also read in full D-UHPS, D-ZNEP, D-KFVS, L-NAOH, B-O7CS and `scripts/window-ui.sh`, and the project Log from line 340.

The review itself is read-only. Check 5's two runs of 4248e14e were taken for it by the lead's worker:
- a suite run on the build host, unmeasured, held against main's CI (`review-overarching-2026-12-11f-suite-times.md`);
- the counted run on the measuring host, with its step lines (`review-overarching-2026-12-11f-suite-measured.md`).

Each finding below was checked against the files by the lead's worker; none was dropped (see "Verification" at the end).

**Findings: 1 Must, 5 Should, 6 Nit.**

## Findings

### 1. Must — Main's suite fails its budget on the measuring host, 166 s of 151, and the two devtools phases of window ui carry it
- **Check:** 5; PILLARS "The cycle stays lean" ("A budget is raised on purpose, in review, with the reason, never by drift").
- **Evidence:**
  - `review-overarching-2026-12-11f-suite-measured.md`: "the suite took 166 s of its 151 s budget", the lock held exclusively, 2.5 % other CPU, powersave, exit 1. The run counts.
  - Step by step against review 39's counted run (136 s): window ui 30 → 56, unit asan 0 → 3 (`terrain_cull_test.c`), and a second up or down on eight others.
  - `scripts/window-ui.sh`'s two devtools phases (from `:194`) are the only change to that script in range. Each starts a server and a windowed client that stays in the world for its key steps; they are the script's first phases to enter the world.
  - On the build host window ui went from 15 s (review 39's run) to 28 s, so the phases cost about 13 s there and 26 s on the measuring host. Without them the counted run is about 140 s.
  - devtools-tracer `STATE.md:66`, the client half's review, S7: "the granted phase keeps its own run rather than riding `trusted`… with `--ticks 10` it costs a server start and a short visit". Every run the task records is unmeasured on the build host.
- **Wrong side:** the code, the two phases as built. The budget is the owner's and was set on purpose. S7's answer rested on a cost nobody read on the host that judges it.
- **Disposition:**
  - A task now, as a defect on main under the pull rule: "window ui back inside the suite's budget: the devtools phases ride existing visits". Its evidence is one `mise run suite-measure` of its tip, with the step lines. Check 5 below says which phase could have extended what.
  - The budget itself is owner call 1. Recommended: no change.

### 2. Should — A merge shows the suite's growth only for the Rust tests, though the rule says "the suite's growth shows at every merge"
- **Check:** 4 and 5; AGENTS.md "Adding a test", item 5.
- **Evidence:**
  - Item 5: "The suite's growth shows at every merge against main (`scripts/suite-times.sh`), and the lead reads it before merging".
  - `scripts/suite-times.sh:2`: "The Rust tests' times of a suite run against main's". It reads one junit report.
  - This range's suite-times file: +5 tests, −6.9 test-seconds. Read alone it says the suite shrank, while the counted run grew 30 s.
  - CI's budget leaves the drawn steps out, so CI cannot show them either.
  - PILLARS judges the whole suite at each overarching review and milestone measure, so finding 1 was caught as designed, but only after main had been over budget since e3a5f371.
- **Wrong side:** the rule's sentence overstates what the script shows. The gap is real for every step that is not a Rust test: window ui, window play, the client, unit and ui steps, and their asan twins.
- **Disposition:** owner call 2, as it changes AGENTS.md and what a merge costs. Backlog either way: "suite-times shows the suite's step lines against main's last counted run".

### 3. Should — The limits on the owner's sheet rest partly on terrain-upload figures from before the sector cull, and limits' record does not say so
- **Check:** 2.
- **Evidence:**
  - limits `STATE.md:52`, at 85ccf750cb: "View: unsettled, holds at 128 m, not 160, bound by terrain-upload's worst frame and the join."
  - `:53`: "160 m broke 4 of 8 (terrain-upload's worst frame 3.1 to 5.7 ms; the join over 5 s once, 5.02 s) and 128 m held 7 of 8 (one 5.8 ms terrain upload)".
  - `:73`, an unticked Harvest item: "terrain-upload's worst frame (up to 5.8 ms at 128 m) makes the view's 128 and 160 m rungs flip run to run".
  - Project `STATE.md:401`, cull-judged on main at 840e3908: "terrain-upload's max stayed under 3 ms in every slice run"; D-DHZV gives the terrain step's max as 1,509..1,995 µs.
  - `:400` puts the proposal on drive-calls/2026-12-11-limits-set; `:401` follows it.
- **Wrong side:** limits' record. It was true of the owner's build, but main no longer has the page-by-page cull that set that bound. What still stands is the join at 160 m (4.78 to 5.00 s of 5).
- **Disposition:** fix directly.
  - Limits' Evidence gains: "The view's terrain-upload bound above is the page-by-page cull's, at 85ccf750cb. Main culls by sector since 840e3908 (D-DHZVLWI4XB3733HL): at 128 m the terrain step's max is 1.5 to 2.0 ms on the reference machine. The 160 m rung is not yet run with it, and its join stays at the 5 s edge."
  - The Harvest item at `:73` drops its terrain-upload half or cites D-DHZV.
  - The lead adds the same note to the limits-set sheet's view question, so the owner does not rule on a bound that is gone.

### 4. Should — slice/terrain-cull closed without the confirmation its design named last, and no `scenarios` run is recorded since the merge
- **Check:** 1 and 2; review 35, finding 5.
- **Evidence:**
  - terrain-cull `DESIGN.md` (deleted at close, in the records diff): "Main's daily run after the merge is the last confirmation, and its first standing run is cited in the slice's Evidence at finalize."
  - fd3847e2: "The close waits on main's first daily scenarios run after 840e3908". 2e3627d0, minutes later: "closed on its judged runs", with no reason given.
  - Project `STATE.md:346`: no anchored run, no store, no timer. Nothing in range changes that.
  - D-DHZV and `:404` cite the six `frame-unsynced` deploys only.
- **Wrong side:** the close, in what it left unrecorded. The slice's own criteria are met by the judged runs. But the run that first showed the breach has not been repeated, and with the documents gone no record says so.
- **Disposition:** backlog, "perf: one `scenarios` run of main at or after 840e3908 on the reference machine, to see the terrain step hold 3 ms where the breach was first seen". It is the smallest existing run that answers this. D-DHZV's Why gains its figure when it is in. The timer and the anchor stay the owner's (already out).

### 5. Should — The project Log names the measuring host twice, puts the cull's judged runs on it, and says noclip is toggled
- **Check:** 2 and 4; PILLARS "One reference machine"; AGENTS.md Drive (a host's name lives in `CLAUDE.local.md`).
- **Evidence:**
  - Project `STATE.md:397` ends "judged on" the measuring host's name "in task/cull-judged". `:401` says the same runs were on the reference machine.
  - `:398`: "the suite measured 136 s of 151 on" the same host name.
  - `:402`: "F12 opens the Luau devtools panel, flight and noclip toggled from the keyboard". No noclip exists: `content/local/client.libsonnet` lists one tool, `DevtoolMechanism` has `Fly` alone (`core/src/content/client.rs:527`), and devtools `PLAN.md` leaves `fly_through` to task/devtools-noclip. e3a5f371's subject says the same, which cannot be changed.
- **Wrong side:** the Log, three times.
- **Disposition:** fix directly.
  - `:397`: "…same runs as the page cull; judged on the reference machine in task/cull-judged; merge 1 of 3…".
  - `:398`: "…the suite measured 136 s of 151 on the measuring host)…".
  - `:402`: "…F12 opens the Luau devtools panel, flight toggled from the keyboard; held for…".

### 6. Should — task/pump-live is in execute with its Purpose, Scope and Context still "TODO"
- **Check:** 4 (an open unit's documents).
- **Evidence:** pump-live `STATE.md:2` "phase: execute"; `:18` "TODO: why this unit exists"; `:21-22` "In: TODO / Out: TODO"; `:25` "TODO: what is already true". Its Log: "initialized", then "phase initialize → execute".
- **Wrong side:** the record. The criteria are good, but a worker gets no scope from it.
- **Disposition:** fix directly, from the criteria and the dropped item (by whoever holds the unit, if a worker has it).
  - Purpose: "The actor table's pump walks every kind across its whole capacity, so a sparse table costs as much as a full one; walk only the live slots, so the pump's CPU follows the crowd."
  - Scope: "In: `core/src/actors/table.rs#pump` and what it needs to find the live slots of a kind; a test that poses and palette are unchanged on a sparse and a full table; a build-host bench. Out: composing's own cost (B-3FGUTOQCAHMLI2S6); the judged reading on the reference machine unless it is free."
  - Context: "The actors' pump is held to 3 ms (D-CBCY4M2MH23FPM7A); any table it adds is sized from declared capacities (D-PSG42SGCEEZ762OS); the earlier figures are wall time, taken before task/pump-cpu."
  - `:31` and `:35` say "on the reference machine" where they carry its host name over from B-3NBA (review 33's finding 7, B-THWL).

### 7. Nit — slice/devtools' DESIGN still says the scripted clicks carry the tool, window-ui's header still says its joins end before the world, and the tracer's notes on key timing disagree with L-NAOH
- **Check:** 4; PILLARS Zero drift.
- **Evidence:**
  - devtools `DESIGN.md:15`: "Everything keyed by the bare intent today (`UiDrawCmd.intent`, `UiRendered`'s `intent`, `pressable` and `at`, the scripted clicks) carries the argument too".
  - `client/src/ui_render.h:31`: "…the tools share a verb, which names none alone, and a scripted run presses them by key." The tracer's unticked Harvest decision says so: "where the slice's DESIGN.md had them carry the argument".
  - devtools `PLAN.md:13` holds two bullets on one line ("…keeps its connection.   - client and UI:…").
  - `scripts/window-ui.sh:2`: "The windowed client's UI on joins that end before the world". The devtools phases (`:19-22`) play in the world.
  - `client/src/ui_window.c:26`: "Dear ImGui takes a key a few frames after it is given (L-NAOHFXKG7EB6FDVD)". The tracer's unticked Harvest learning (`STATE.md:81`): "Dear ImGui acts on a navigation key in the frame it is given". L-NAOH `:16`: "Input injected into ImGui lands three frames later".
- **Wrong side:** the DESIGN, the PLAN's formatting and the script's header. The two timing sentences need one of them reconciled when the learning is recorded.
- **Disposition:** fix directly.
  - `DESIGN.md:15`'s sentence becomes: "The draw command and the rendered frame's ask carry the argument (`UiDrawCmd.tool`, `UiAsk`), so that two toggles of verb `tool` stay apart; `pressable`, `at` and the scripted clicks leave a tool's controls out, and a scripted run presses them by key."
  - `PLAN.md:13` is split back into its two bullets.
  - `window-ui.sh:2` becomes "The windowed client's UI, on joins that end before the world and, for the devtools, in it".
  - At the tracer's finalize, the learning is written against L-NAOH's "lands three frames later", saying which holds for a key.

### 8. Nit — D-UHPS's list of the keys checked together lacks the devtools key
- **Check:** 1; PILLARS Zero drift (lists belong to the file that enforces them).
- **Evidence:** `D-UHPSJ722ZYLIDYK3:30`: "content checks the kit slot keys, the debug text's and the profile's (slice/perf-hud) together when it loads". `core/src/content/client.rs#validate_keys` now also names `controls.devtools_key` (`:314`).
- **Wrong side:** the record. It copied a list that the code grew.
- **Disposition:** fix directly: "…content checks every key it names (`ControlsContent::validate_keys`) together when it loads, and against the keys the client still holds for itself…".

### 9. Nit — A host address and a host name in unit documents, for the fourth review running
- **Check:** 4; reviews 37 (finding 8), 38 (finding 9) and 39 (finding 7); B-XWANJNOWSNDY73G7.
- **Evidence:**
  - devtools-tracer `STATE.md:64`, written in range: three dert links as full http URLs with the build host's address. Review 39's fix gave avatar's the form "through dert (`/_/s/…`)".
  - limits `STATE.md:51`: the fix kept the owner's desktop's host name as a folder name, where review 39 gave `owner-desktop/trials`. 3e958b90 says this was on purpose, "as it is on disk".
  - pump-live `:31` and `:35` (finding 6) and project `:397-398` (finding 5).
- **Wrong side:** the records.
- **Disposition:** fix directly: the three links become "dert (`/_/s/k77tczlrlu`, `/_/s/csfstloqmx`, `/_/s/qnbmiilu4b`)". Limits' folder name is the lead's call. B-XWAN gains: "Review 40 found it again in a document written the same hour as review 39's fixes: count it a defect on main."

### 10. Nit — `--ui-clicks` now takes keys, and the code calls the same thing clicks and steps
- **Check:** 3 (one term per thing).
- **Evidence:** `client/src/ui_window.c`: `Step`, `next_step`, `STEP_KEY_CODES` and `ui_window_steps_left` beside `clicks_valid`, `clicks_made` and `UiWindow.clicked_revision`. `clicks_valid`'s usage error (`:95`) repeats the key names that `STEP_KEY_CODES` holds. The flag is `--ui-clicks` in every script that drives the UI.
- **Wrong side:** the code, mildly. The old name is kept for what is now a wider thing.
- **Disposition:** backlog, "one word for the windowed client's scripted steps: `--ui-steps`, with the fields and the usage error following the key table". It waits under the pull rule.

### 11. Nit — Two backlog items and a decision carry text the range made stale or shows wrong
- **Check:** 2.
- **Evidence:**
  - `B-NN2IDHGQDW4H4W6O:11` still describes the ring bucketing "in `list_seen` (client/src/terrain.c)" as work to do. A note appended below says it is done.
  - `B-NNFFWHQAEXZUY52L`: "both open designs… add to the suite next, inside a 15 s margin". The margin is now −15 s.
  - `B-FT756UI4Z2EMO6IA:12`: "The pinned sokol has `sg_draw_indirect`". D-3HPAQES75JLJC2T7's Context (`:17`): sokol_gfx is "a portable subset… with no indirect drawing or bindless". The sokol `client/deps.pin` has pinned since 2026-12-04 (53d67d8a, before D-3HPA's date) declares `sg_draw_indirect` (its `sokol_gfx.h:6323`), so the decision's Context was wrong when written.
- **Wrong side:** B-NN2I and B-NNFF, made stale by the range; D-3HPA's Context, wrong from the start. B-FT75 is right.
- **Disposition:** fix directly.
  - B-NN2I: its first note is replaced by "Done by task/sector-cull: `client/src/terrain_cull.c#list_runs`, checked by terrain_cull_test.c." The title keeps the second note's subject.
  - B-NNFF gains: "Review 40's counted run at 4248e14e took 166 s (its finding 1); its step table is beside review 40's report. Read 3a8cfb16's steps against both."
  - D-3HPA's Context: "with no indirect drawing or bindless" becomes "with no bindless, and indirect drawing (`sg_draw_indirect`) only as a draw call, not a GPU-driven pipeline". Its decision does not rest on the clause.

### 12. Nit — What the two tracers in range owed after merging is not on record, and cull-judged's line does not say it is records-only
- **Check:** 4; AGENTS.md Drive, "after a tracer merges" and cadence.
- **Evidence:**
  - Drive: after a tracer merges "it goes on the demo server… a note 'what this taught about the big picture' goes beside the milestone; then a direction review runs".
  - Beside the milestone there is one such note, `tracer-night.md`.
  - Project `:397` (sector-cull, the tracer of terrain-cull, since closed) and `:402` (devtools-tracer's client half) name no demo server, note or direction review. terrain-cull's PLAN (deleted) said of its tracer: "After the merge it goes on the demo server… What the owner should find there is no change."
  - `:401`, cull-judged: "merged and closed", with no CI run and no "(records)". `:399` says "(records only)".
- **Wrong side:** the Log. The devtools tracer's steps are due, not late: it merged minutes before the range's end. For sector-cull the slice closed with them unrecorded.
- **Disposition:** fix directly: `:401` gains "(records only, not counted)". The lead logs for each tracer what was done. Whether a tracer that changes nothing visible owes the three steps joins B-LZ2XI47JWYOG5NVT's question, as one more clause of the same rule.

## Ranks
- **Raised to structural by this review** (done in this review's commit, `dp importance`):
  - **D-ZNEPML7YU2PGJMU4** (changed in range, a ref only). Leaning on it:
    - D-ZS43 (structural), D-F63W and D-DN5S;
    - D-DHZV, which argues the sector's edge from its run length;
    - L-GD2F, night's design, the milestone's PLAN, B-NUZC, B-SNHZ and B-GFEC;
    - `core/src/pages.rs`.
  - **D-KFVSEX4SLQPSYIIH** (older; the range leans on it). Its rule that a client mirror of the core's tables drifts is now the stated reason for where the sector grouping lives (D-DHZV's Why, `core/src/pages.rs`). D-ZS43, D-DN5S and `core/src/content/reach.rs` cite it too.
- **Stay as they are:**
  - **D-DHZVLWI4XB3733HL** (added): local. One slice made it and nothing outside leans on it yet. To watch: it fixes a C API contract (`MorkTerrain`), and a farther view (limits) or B-FT75 would be the second unit.
  - **D-WVI7RZ4E2DOVIKAN** (added): local. L-LV4X and B-DB44 point at it. task/devtools-noclip's third mode will be its second unit.
  - **D-TKTNTXRXZDPJEZTA, D-UHPSJ722ZYLIDYK3:** structural, as review 39 raised them. D-UHPS gained a fourth set of keys in range, which fits.
  - **D-CBCY4M2MH23FPM7A, D-WBK5FRXWG7ZVCJJW, D-WCWESEXMPEBP7WGG:** already structural.
  - **D-U7L7SO3U36QOEKYE:** local; a ref moved only.
- No cornerstone move is proposed. One wording note for the owner's eye, not a call: D-B55F and D-KLDR say the server "admits or refuses" an intent, where D-WBK5 keeps "refuse" for malformed input and says a mode is "denied". It can ride with ts-content's call 5, which already moves cornerstone wording.

## Check 5: the suite against the rule
- **Measured and counted** (the measuring host, 4248e14e): 166 s of 151, failed (finding 1). The step table beside review 39's is in `…11f-suite-measured.md`: window ui 56 s (was 30), rust tests 60 (59), window without assets 14, glue 8, unit asan 3 (0).
- **Build host, unmeasured:** 105 s, passed, time not judged; window ui 28 s (15 at review 39's run).
- **Rust tests:** 854 against 849 (the range's start, main's newest run gh listed as passing); 198.6 test-seconds against 205.5. Crowd 21.1 s of its 42.0 target, viewer 8.3 s of 19.8. The walk scenario stays at 6.6 s. The two lossy-link tests read 6.8 and 6.1 s, so review 39's 11.3 s was the loaded host, as it guessed.
- **Tests added, each in its module with no server (item 1):**
  - `core/src/pages.rs`: `a_mesh_of_no_pages_holds_no_sector`, `the_live_pages_stay_grouped_by_sector_through_churn`, `the_sectors_fill_to_the_chunks_held_and_empty_again`.
  - `core/src/content/client.rs`: `the_devtools_key_is_a_key_no_other_control_has`, `the_devtools_are_a_bounded_list_of_tools_each_named_once_in_words_a_player_reads`.
  - `client/src/terrain_cull_test.c`, in unit-test, which links no core (L-L442GBFULEZ7UFD4). It is the 3 s under asan.
  - `client/src/ui_test_main.c`: `test_toggle`, `test_base_devtools`, `test_devtools_keys`.
- **Extended, not added (item 2):**
  - `server/tests/support/mod.rs#sky_light` asserts the sector contract on the real view.
  - The harness's first-frame tests take 0.5 s and the sokol span (review-39-fixes).
  - `keys.rs`'s held-keys test.
- No test was removed.
- **Tests that start a server:** none under `server/tests`; `servers.txt` and `tools/harness/tests` are unchanged. Outside it there are two, the window-ui phases, which support does not refuse (item 3):
  - **The granted phase could have extended an existing phase.**
    - `trusted` (`window-ui.sh:92`) and `forget` (`:143`) each already end with `trust`, join and take a shot.
    - The key steps append to either's `--ui-clicks`, since the visit stays in the world until all are taken.
    - The key shots are named by step, so they collide with nothing, and the assertions grep one log either way.
    - That saves a server start, a client start and a join. How much of the 13 s that is, nothing splits.
  - **The denied phase cannot share a server:** it needs the `devtools-denied` set. What only it holds is narrow: the welcome's admission reaching the panel through the windowed client (`ui_window.c#devtools_shown`), and Escape closing the panel. `test_base_devtools` holds the panel's denied look, and the walk scenario under a server granting nobody holds the denial; Escape can be pressed in the granted visit. Whether the remaining seam is worth a server and a windowed client is finding 1's task to weigh.
- **Wall time (item 4):** no new assertion on it. The new waits are counted in frames (`KEY_SETTLE_FRAMES`, `KEY_STEADY_FRAMES`), and `timeout 60` is the hang guard.
- **Ledger:** the step passed; no new entry.
- **Item 6:**
  - The sector cull's claim rests on six `frame-unsynced` deploys, a part of `scenarios`; `scenario-world` draws nothing and could not answer.
  - The devtools client half says nothing was measured and names the gap.
- **The practice:** finding 2.

## Still open from earlier reviews
- **Review 39:** findings 1 to 9 are carried out, confirmed in the files.
  - Finding 1: D-WVI7 exists with its refs. D-WBK5's verb line, D-TKTN's Consequences and B-DB44's note are in. `protocol.rs`'s comments follow. The Harvest line is ticked.
  - Finding 2: `trials.json` holds 500000. `Logs::sokol_span` and the `sokol-span` figure are in. D-CBCY and B-GFEC say 0.5 s. B-4PXZ is gone.
  - Finding 3: D-WCWE's title and Decision say the move is pending slice/ts-content.
  - Finding 4: ts-content's design half and its call 7.
  - Finding 5: B-NNFF exists; its run is not taken (finding 11). This review's step table answers part of it.
  - Finding 6: B-3ODH folded into B-DK4T.
  - Finding 7: limits, ts-content and beam fixed, and B-XWAN filed. The shape recurs (finding 9).
  - Finding 8: devtools' PLAN and DESIGN, with the slip in finding 7.
  - Finding 9: avatar's two lines, and B-FWUT.
  - Finding 10: B-LZ2X, `needs: owner`, still open.
  - Ranks: D-TKTN and D-UHPS carry `importance: structural`.
- **Review 35, finding 5** (no anchor pinned, no daily timer): unchanged, and it now has a cost on record (finding 4).
- **Review 35, finding 4 (in part) and finding 7:** B-BCBM is open.
- **Review 33, finding 7:** B-THWL is open. The reference machine's name stands in D-CBCY, D-ZNEP, D-3HPA, B-GFEC's title and many learnings, and a unit opened in range carries it (finding 6).
- **Review 36, finding 4:** B-TTSV, B-OR5T, B-NR6T, B-EMEV and B-DK4T are all still open.
- **B-O7CS** (the size trend's backfill): open, unchanged.

## Holding
- **The sector grouping against the cornerstones:**
  - **D-PSG4:** `PageList::new` lays the sectors, their table and both link arrays in the session's arena from `mesh_pages` and `resident_chunks`. `show` and `hide` allocate nothing. The client's copy is allocated once in `terrain_cull_init` from the same session spec, as `terrain.c`'s lists were before. A count past its capacity is refused (`terrain_cull_take`).
  - **D-EXHB and PILLARS' C API contract:** the grouping is the core's and the test the client's; `MorkTerrain`'s doc states the contract; `MORK_SECTOR_CHUNKS` and `MORK_NO_PAGE` are held to the core's by const asserts; the view is written only on success; the client bounds its walk by the counts, whatever the chains hold.
  - **D-276Z:** the sector key is integer `div_euclid`. The floats are the client's picture, not the sim's. The box-rounding argument is in the code (`terrain_sector_box`) and held by a sweep test.
- **D-DHZV:** all five refs resolve. Its figures match cull-judged's close and L-C7YA. `SECTOR_CHUNKS`'s comment cites it. "Sector" is in D-WBK5.
- **The devtools panel against the cornerstones:**
  - **D-KLDR:** the panel is a screen of `content/ui/base.luau`; the script reads a read-only view and acts through one intent, `{verb = "tool", tool = id}`, whose id is checked against the listed tools as the tree is built; the view model carries the tools only while the panel is open; nothing comes from the server but the admissions.
  - **D-3POL and "content holds the values":** the key, the switch and the tools (id, words, mechanism) are content, bounded and checked at load; a mechanism the engine lacks is refused; the engine's words are `fly`, `descend` and `devtools`, and "Flight" is content's; the look's new colours are content, held by ui-test's style-slot check.
  - **D-B55F:** the client only asks (the input's nullable mode); the panel shows a tool on only when the server's snapshot says the player moves so; a denied tool is disabled with the server's reason; a mode asked while not placed is dropped.
  - **PILLARS' C API:** `MorkDevtools.enabled` crosses as a byte; `MORK_MAX_DEVTOOLS`, `MORK_DEVTOOL_ID_BYTES`, `MORK_HELD_KEYS` and `MORK_MODE_ADMISSIONS` are held by const asserts; `types.luau`'s verbs and tags are held to the client's by `test_types`.
- **D-UHPS:** the devtools key goes through the one clash check, and Left Shift is a held key of the walk's.
- **README:** the devtools paragraph says what the code does: F12, Escape, Down, Space or Enter, Left Shift, and `devtools.grant`.
- **Records following code:** no ref names `list_seen` any more; the records' refs point at `terrain_cull.c#terrain_cull_list`, which exists. L-L442's two files exist. L-NAOH and D-KFVS, cited from new code, exist. `dp check` passes.
- **The Log and the cadence:** each code merge in range has its CI run, and the counted ones their count (`:397`, `:402`, `:404`). The review-fix merge says it is not counted (`:403`). The third counted merge (347d698f) changes one code comment beside its records; the cadence exempts only `.work/`-only merges, so it counts by the letter.
- **Backlog removals are right:** B-3NBA (now task/pump-live), B-3ODH (in B-DK4T), B-4PXZ (applied), B-5BSN (dropped on a measured 63..70 µs).
- **To watch, not findings:**
  - Which modes are a developer tool's is still code (`server/src/devtools.rs`), as review 39 noted.
  - `window_main.c#MODE_NAMES` is a second place a new mode must be named, and nothing holds it to the core's.
  - A new Jsonnet set (`devtools-denied.jsonnet`) was written after D-WCWE, which D-WCWE allows until the port.
  - task/devtools-tracer carries nine unticked Harvest lines, five of them decisions, about code now on main. It is open and awaiting the owner, so they are due at its finalize; finding 7 names one that already disagrees with a record.

## Not checked
- CI's runs beyond listing main's, the sheets (limits-set, ts-content, devtools, beam) and the dert shelf.
- Whether the merges in range have lines in the size trend (the integrate rule).
- Whether anything went on the demo server.
- The final STATEs of terrain-cull, sector-cull, cull-judged and review-39-fixes beyond what the diff and commits quote, among them why 2e3627d0's close did not wait.
- `PosTable` and the session footprint test.
- The server's `devtools.rs` and `sim.rs`, which were not in range.
- Where a devtools phase's 13 s goes: no log splits it.
- D-WVI7's claim that the last build's kind byte has six idle bits.
- beam, join-split, night, avatar and test-shape beyond the lines cited; the milestone's PLAN.

## Calls for the owner
1. **The suite is 15 s over its budget on the measuring host. Keep 151 s, or raise it?**
   - **Recommended: keep 151 s.** The rise is two phases of one script. One could ride an existing visit, and the other holds a narrow seam (check 5). A task brings window ui back and proves it with one counted run. PILLARS asks that a budget be raised "on purpose… never by drift", and this would be drift.
   - Alternative: raise it to about 175 s, with the reason that the windowed client now has in-world UI to test and more will follow (the inventory, noclip). That is honest if such phases are wanted one per feature, but it is the growth the rule for adding a test exists to stop.
   - Alternative: keep the budget and drop the denied phase outright, leaving its seam to ui-test and the walk scenario.
2. **When is the suite's time judged for a change that adds to a step `suite-times.sh` does not show?**
   - **Recommended:** a unit that adds or lengthens a suite step that is not a Rust test takes one `mise run suite-measure <tip>` before its merge and puts the step lines in its Evidence. "Adding a test", item 5, says so, and says `suite-times.sh` covers the Rust tests only. This costs one run of about five minutes on the measuring host, only for such units.
   - Alternative: every merge takes a counted run. The surest, but it queues every merge behind the measuring host.
   - Alternative: leave it to the overarching review, as now. Main can then sit over budget for three merges, as it did here.

Already out and still open:
- **B-LZ2X** (`needs: owner`): what a `.work/`-only merge owes. Finding 12 adds a clause: whether a tracer that changes nothing visible owes the demo server, the note and the direction review.
- **The limits-set sheet** (actors, view, players, and B-MXZF's shelf store): the view question should carry finding 3's note before it is answered.
- **slice/ts-content's seven calls** (drive-calls/2026-12-11-ts-content).
- **task/devtools-tracer's look and feel:** the panel's place and words, the keyboard cursor, and the flight speeds.
- **task/beam's sheet** (drive-calls/2026-12-11-beam-measured).
- **The daily scenarios timer and the anchor** (review 35, finding 5): finding 4 is what their absence has now cost.
- **join-split's "playable" moment** and **avatar's feel**, as before.

No settled call was found not to fit.

## Verification
Every finding was checked against the files after pi's run. None was dropped. Four were adjusted:
- **Finding 1:** the build host's window ui before the range (15 s, review 39's run) is added, which puts the phases' cost there at about 13 s.
- **Finding 7:** `window-ui.sh:2`'s header, which the devtools phases made untrue, is added.
- **Finding 11:** pi could not see the pinned sokol. Its `sokol_gfx.h` declares `sg_draw_indirect`, pinned since before D-3HPA was written, so D-3HPA's Context is the wrong side, not B-FT75.
- **Ranks:** the two raises are made in this review's commit, as check 1 says, rather than left to the fixes.

pi's preamble said "nothing built or run". That is true of the review, but not of check 5's inputs, which the worker ran; the scope paragraph says so.
