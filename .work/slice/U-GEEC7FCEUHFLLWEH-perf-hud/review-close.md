# Review: slice/perf-hud close-out harvest (U-GEEC7FCEUHFLLWEH)

One Must, eight Should, nine Nit. Every ticked Harvest item is carried by the record it names, and the refs I checked resolve to real symbols. The blocker is in the perf line, whose row and block sizes are stale. I read code and records only; nothing was built or run.

## Must

**M1. The perf line's row and block sizes are stale. The perf line is wrong.**
- The draft says "a row 208 bytes, the process block 0.67 MB to 1.42 MB with the base set's 3600 rows".
- `capi/src/timings.rs:1021` asserts `size_of::<FrameRow>() == 224`. `MORK_TIMINGS` is 22 (`timings.rs:28`), and 208 was the size at 20 timings (STATE Evidence, task 2: "all 20 timings").
- The rows alone are now 3600 × 224 = 806,400 bytes, against 748,800. Two more histograms sit in `Timings` as well, so 1,418,688 is not this tree's block.
- Fix: re-read the footprint line from a play run at the tip and state 224 and that figure. Fix it before the commit, since a commit message cannot be corrected after the merge.

## Should

**S1. The perf line drops "uncontended" and then overclaims. The perf line is wrong.**
- The Harvest item says "one thread so uncontended". `review-task3.md:50` asked for that word in the perf line, because the four statics in `heap/src/lib.rs:20-26` share a cache line that every allocating thread writes.
- The draft says "the benches answer the allocator's cost". They answer only the single-thread cost; DESIGN's Cost says the cost falls mostly on the net runtime's threads.
- The contended cost is a gap with no backlog item and no acceptance. Either add a note to B-HFQL4VYHNZAJF3MU, which already reworks these counters, or accept it in words.

**S2. "Inactive when hidden, which they are" omits what still runs. The perf line and D-A3HBOSADRIICXLOX are incomplete.**
- `window_main.c:1077-1091` (`debug_text_step`) reads the resident bytes at the cadence at every level, hidden included, before the level check. That is a system call of some 2 us every 250 ms.
- The row and the boundary also run each frame (`window_main.c:1133`).
- STATE's Evidence says this and judges "no change was needed". D-A3HBOSADRIICXLOX's Consequences says only "the figures do no work … (rows are kept regardless)", and D-3VDU7EYUH6OTQACC does not say the read is level-independent.
- The condition is the owner's. The perf line should name the two things that run regardless, so the acceptance is read against what the code does. D-3VDU7EYUH6OTQACC or D-A3HBOSADRIICXLOX should carry the resident read with its reason: a profile's rows hold it whatever the text showed.

**S3. B-AXYGBFVQIU2HCM7K's cost figure is stale. The record is wrong.**
- It says "widening the cells costs 80 bytes a row, half again".
- At 22 timings the micros cells are 88 bytes, on a 224-byte row: about two fifths.

**S4. B-XOH63T5ZA743IE4T says "none was a missed refresh", which its evidence does not support. The record is wrong.**
- The Harvest said "without a missed interval". The same profile's Evidence has frame-interval p99 22.0 ms and max 44.5 ms against a 16.6 ms median.
- The reader's "stood out" test is twice the usual interval (`STANDS_OUT`, `tools/harness/src/profile.rs:42`), so 33 ms. "Absorbed" therefore means "did not stand out by interval", not "no refresh was missed".
- Reword to what the reader showed: the spikes' frames did not stand out by their interval.

**S5. D-I5GSIHYGAOW5AU7W's Context misdescribes edit-shown. The record is wrong.**
- It says both the workers' jobs and "how soon an edit shows" are "recorded on other threads while the frame runs".
- Edit-shown is counted by the replica into a histogram `Timings` hands it (`capi/src/state.rs:1045-1047`). `MorkTiming::EditShown`'s doc times it "from its arrival in a pump to the pump that holds the chunk as edited", so it appears to be recorded on the API thread; I did not trace the `record` call itself.
- Its reason for going through totals is that it is counted off the frame's calls, into a histogram the replica holds, as `BETWEEN_FRAMES`' doc says. Only the workers' timings need the release/acquire ordering.

**S6. Provenance to files that close deletes. The records are wrong.**
- D-I5GSIHYGAOW5AU7W's Why has "(task 2's review, S1)".
- D-PIAEOLWOK77F3LCH's Why has "(task 1's review verify, nits)".
- D-LW2OXSGM5EGUZVDO's Context has "task 5's review".
- B-AXYGBFVQIU2HCM7K's Notes has "task 1's review N3".
- The reviews sit beside the unit and go at finalize. `review-task4-verify.md:67` already asked for these to be dropped when promoting.

**S7. `MAX_FRAMES_KEPT`'s doc is stale, and D-XVWXYN6GFWMFU3RM leans on it. The code comment is wrong.**
- `core/src/content/client.rs:369-372` says the bound holds the rows "to some 11 MB".
- 65,536 × 224 bytes is 14.7 MB.
- D-XVWXYN6GFWMFU3RM's Consequences rests on this "declared most".

**S8. Criterion 4's Evidence leans on silence. The Evidence wording is wrong; the criterion holds (see Criterion 4 below).**
- The line ends "the owner has since played the build and sent its profile back with no note".
- AGENTS.md says unreceived feedback is never approval. Drop that sentence as support.
- The closing commit should say what happened: the owner chose the layout and its four steps from shots of the built levels.

## Nit

- **N1. D-UHPSJ722ZYLIDYK3:** the new second Consequences bullet repeats most of the first ("refuses a key bound twice or one the client still holds"). Fold them into one.
- **N2. D-LW2OXSGM5EGUZVDO:** it omits the known imprecision that `Cause::Quit`'s doc and `review-task5-verify.md:28` carry: a key pressed in the run's last frame has its stall read as the game's. It belongs in Consequences. The accepted "F9 in a scripted run's last frame stays unwritten" lives only in STATE's log, which close deletes.
- **N3. D-5QPEDHF3UKEQ3AYX:** the ref `FrameRing::recent` is one of two callers. The passing-over is in `FrameRing::walk_window`, which `recent_heap` uses too.
- **N4. D-ZLBCE3LC52AB4MYZ:** the title says "the profile reader's judgement" while D-57S2MQ6CN7OCSSDO says nothing judges a profile. Prefer "what stands out". Its third clause (the GPU's timings known by their clock) is D-NCJSPMDO3C5R73WT's subject; a cross-reference would do.
- **N5. D-57S2MQ6CN7OCSSDO:** "which a stamp must" would be better cited to the stamp's own decision (D-RD4MSZ2KP…, by its title in the listing; I did not open it) than to D-CBCY4M2MH23FPM7A alone.
- **N6. Perf line:** "the resident bytes' read some 2 us" is the Linux read; Windows is unmeasured. The Harvest's bound case is dropped: at 65,536 rows the walk is some 12 MB, and `redraw_ms` may be 1. That is content's choice, but say "at the base set's values".
- **N7. STATE Evidence, criterion 3:** the `window_main.c` line numbers (955-958, 316-319, 1001, 946-954) are stale. They are now 1088-1091, 351-354, 1133 and 1079-1087. This only matters if the commit quotes them.
- **N8. Unharvested data point:** the owner's profile shows one 34 ms CPU frame at 1.2 s, with `visit` at 28.4 ms. It looks like B-XPGFJ6GACLA4TNIO's stall when a session opens; a note there would keep it.
- **N9. No learning is harvested.** The slice's lessons sit in the decisions' Whys, which is acceptable; just confirm it is deliberate, as PLAN task 6 names learnings.

## What holds

- **Harvest coverage:** all 21 decision items, the four new backlog items and the three done earlier are carried by the record named. The three merges read as one decision each and lose nothing:
  - the count's ordering into D-I5GSIHYGAOW5AU7W;
  - the log giving way into D-A3HBOSADRIICXLOX;
  - the cadence bound into D-XVWXYN6GFWMFU3RM.
- **Records against code:** the claims I checked hold at their refs, apart from the findings above. That covers:
  - `Histogram::record` and `totals`, and `Taken::take`;
  - `FrameRing::begin` carrying the resident bytes, and `clear`;
  - `Profiles::write` using `create_new` with no sync;
  - `Cause`, `cut_short` and `move_gpu_back` in the reader;
  - `DebugTextContent::validate` and `validate_keys`;
  - the `heap-counts` feature in `capi/src/lib.rs:21`, `scripts/build.sh:147` and `scripts/window-play.sh:109-116`;
  - `core/src/machine.rs` reading /proc.
- **Shape:** no code blocks or step lists. D-LW2OXSGM5EGUZVDO and D-I5GSIHYGAOW5AU7W are heavy on mechanism but stay prose with their why.
- **Duplicates:** none found. D-PIAEOLWOK77F3LCH and D-N7PZZQLOWDUEVKMN cover different sides of the write. D-57S2MQ6CN7OCSSDO applies D-CBCY4M2MH23FPM7A and does not restate it.
- **Importance:** structural fits D-IQJ6MADYRW2U22CP (every later timing and figure rests on it) and D-VAAD24RDEIIVB3Y6 (one global allocator a process; capi, test-support, the server's tests and B-HFQL4VYHNZAJF3MU rest on it). The rest are rightly local.
- **Perf line's shape:** work done, work not done and gaps are all present, and both gaps are backlog items. Its figures match STATE except for M1, S1 and S2.

## Criterion 4

The proof holds as the owner's approval; no further judgement is owed. The owner picked `four-table-beside-state` and `log-gives-way` from shots of the built levels. A choice among built variants is a stronger act than a yes. Two limits apply:
- It covers what the shots showed. That rests on STATE's claim that `client/src/figures.c` is unchanged since e1655916, which I cannot verify without git; the lead should confirm with `git log e1655916.. -- client/src/figures.c`.
- It must not be propped up by the later silent play (S8).

## Blocks `dev-proc close`

- M1 blocks it.
- S1 to S4 should be fixed in the same pass. They are wording in the commit message and in records created by this very diff, so they are cheapest now.
- Branch CI at the tip remains the lead's before the merge, as STATE says.
