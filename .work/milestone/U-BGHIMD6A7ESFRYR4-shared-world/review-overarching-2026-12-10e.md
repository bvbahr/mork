# Overarching review 27 (2026-12-10), range 9a204938..63babaeb

Run by a fresh reviewer agent (pi timing out on this host) on main at 63babaeb; findings below as it gave them, then what the lead did with each.

## Dispositions
1–6, 8, 9 and the first half of 10: direct fixes, applied on branch review-27-fixes and merged with it.
7. The refresh gate and the presenting allowance: the owner's call, question refresh-gate-allowance on drive-calls/2026-12-10-trials.
10 (second half). The missing merge counts: the project log notes trial-rungs, kit and first-person as merges 1, 2 and 3 of 3 since the review at 9a204938, in this review's line.

## Findings

Ten findings, most severe first. Review 26's five fixes all hold. Main is now at 314a4c6b (task/ci-margin opened from B-CL5LKDCO7HXV6JC7, after the range); nothing below depends on that commit.

### 1. task/kit closed without its parent slice recording it; its evidence and perf line went with its STATE
- **Kind:** records-vs-records
- **Sides:**
  - Night PLAN, `.work/slice/U-UPRHFJO5K7EPJW3G-night/PLAN.md:23`: `- [ ] 2. kit (tracer)` is still unticked.
  - Night STATE, `.work/slice/U-UPRHFJO5K7EPJW3G-night/STATE.md` (Evidence, Log): only task 1 is recorded.
  - Line 24 (`3. glow`) does not mention that glow was split into task/glow (U-5DWCWPASYBQVMSTS) and task/glow-draw (U-RPLKHXZCGF4SVGVI).
  - Against this: kit was merged at a2437ca4 and closed at ab7c37a9. Its deleted STATE (`git show ab7c37a9^:.work/task/U-IYXAFHTWF2HGBZOM-kit/STATE.md`) held:
    - the perf line: server block +1,280 B, datagram 1,146 → 1,142 B, send rate 771 → 769 kbit/s, terrain p99 at most 5.44 of 7 ms over ten interleaved runs
    - the merge commit and the CI run.
  - Compare: avatar's PLAN was ticked for first-person, and limits' STATE got trial-rungs' trials.
- **Wrong side:** the slice records. PLAN §2's perf line has no evidence left on main, and the slice close gathers "each child's line above".
- **Fix:**
  - Tick step 2 with a2437ca4, its CI run and the owner-sheet status.
  - Add a night STATE Evidence line carrying kit's perf figures and D-P4LVRTC4GUFM4IHU, L-LV4XWVD3MPHJB3NI and B-7HLZBAHHXMOUANL6.
  - Rewrite step 3 to name the two child units.
- **Disposition:** direct fix.

### 2. Night DESIGN/PLAN still give the cone to kit, and the "What already exists" table is half updated
- **Kind:** docs-vs-code
- **The cone:**
  - DESIGN `.work/slice/U-UPRHFJO5K7EPJW3G-night/DESIGN.md:185-188` specifies `shape: point | cone` and `MAX_CONE_RANGE_M` in kit's `items.json`. Line 397 lists "a range past `MAX_CONE_RANGE_M`" among load refusals.
  - PLAN `PLAN.md:71` lists `MAX_CONE_RANGE_M` among kit's changes.
  - The code has `core/src/content/items.rs#LightShape` with `Point` only and no `MAX_CONE_RANGE_M`. That was a deliberate kit call (B-7HLZBAHHXMOUANL6: the cone and its bound come with task 6).
- **The table:**
  - Kit corrected `DESIGN.md:39` (MAX_ACTORS 31 at 36 B).
  - Still stale:
    - `:41`: "`Kit` … An empty struct … (characters.rs:90–101)"; it is now the `Kits` table, `server/src/characters.rs:76-104`.
    - `:42`: "Items | none".
    - `:43`: `ActorWire { id, incarnation, kind, state }` "No field for what an actor wields". It now has `last_build` and `wielded` (`core/src/protocol.rs:362-367`).
    - `:40` and `:241`: cite `remotes.rs:103–122`, which has moved and now includes the own row.
  - `:420` appends an amendment instead of replacing the text: "At `MAX_ACTORS` 34 (31 since task/kit; task/glow measured its slots at 1.77 MB) the point grids were 1.9 MB…". PILLARS says to replace superseded text. It also cites an unmerged branch's figure.
- **Wrong side:** the docs. glow, glow-draw and beam are built from them.
- **Fix:**
  - Move `cone` and `MAX_CONE_RANGE_M` to Part 4 / PLAN §6, citing B-7HLZBAHHXMOUANL6.
  - Rewrite rows 40-43 to cue the current symbols without line numbers.
  - Replace line 420's figures with a pointer to the session-footprint test.
- **Disposition:** direct fix.

### 3. Duplicate backlog item: the own head hidden in the eye pass only
- **Kind:** records-vs-records
- **Sides:**
  - New: `.work/backlog/B-23DMWYSY44BVBNMA-hide-the-own-head-in-the-eye-pass-only-once-lights.md` (filed by first-person's harvest).
  - Existing since 2026-12-08: `.work/backlog/B-ZOND2E2NNMDZ3CSW-hide-the-player-s-own-head-and-neck-only-in-the-ey.md`, same item. It is already cited by `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/STATE.md:72`.
- **Wrong side:** B-23DM, the newer copy.
- **Fix:** fold B-23DM's notes (from task/first-person; "take up with the first shadow-casting carried light") into B-ZOND, delete B-23DM, and repoint first-person STATE's harvest line.
- **Disposition:** direct fix.

### 4. Avatar DESIGN §4 and STATE still describe first-person as future work
- **Kind:** docs-vs-code
- **Sides:**
  - `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/DESIGN.md:210-217` (Near plane):
    - says "expect the test to ask for `near_m` 0.05" and "task 6 bounds them by the sweep or checks the corner radius at load"
    - says the sweep asserts no vertex lies within the corner radius
    - names `FOV_Y_DEGREES` and `NEAR_METRES`.
  - The code:
    - `core/src/content/view.rs:24-34`: the constants are `MIN/MAX_FOV_Y_DEGREES`, `MIN/MAX_NEAR_METRES` and `FIRST_PERSON_CLEARANCE_METRES` 0.1.
    - `view.rs:169-177` checks the corner at load; `near_m` is 0.05.
    - `core/tests/first_person.rs` measures faces against the clearance and exempts strikes aimed more than 25° up (an owner call).
    - All of this is recorded in D-AU2CCJZVZMBZ6TH4.
  - `DESIGN.md:192`: "(a backlog item, in the Harvest)" is now B-ZOND2E2NNMDZ3CSW.
  - `STATE.md:27`: "first person (task/first-person) and the measurement remain". It was merged at e23a2c42 and is held on drive-calls/2026-12-10-first-person; no Evidence line records it.
- **Wrong side:** the docs.
- **Fix:**
  - Replace the Near-plane bullet with a cue to D-AU2CCJZVZMBZ6TH4, `FIRST_PERSON_CLEARANCE_METRES` and `near_corner_metres`, plus the open strike-up call.
  - Cite B-ZOND at line 192.
  - In STATE, say first-person is merged and held for the owner, and add an Evidence line.
- **Disposition:** direct fix.

### 5. first-person's perf line omits that the own row is now always drawn
- **Kind:** code-vs-records
- **Sides:**
  - `.work/task/U-6JQWEWDZRKE324OF-first-person/STATE.md:61`: the perf line covers only the sweep test's runtime.
  - The same STATE's Evidence says a null eye now draws the own row whole: "one more doll in every connected run … measured visits are not like-for-like".
  - The code does this in `core/src/actors/table.rs#pump` and `capi/src/remotes.rs` (own row no longer skipped).
  - AGENTS.md:93-98 requires every perf gap to be fixed, filed as backlog marked perf, or accepted by a decision.
- **Wrong side:** the record. The frame runs' baselines shifted without that being stated where a reader of budgets looks.
- **Fix:** add to the perf line: the extra doll per connected run (CPU pump and GPU draw), the baseline shift, and that it is measured by avatar task 7 (own-body fill). Name that in avatar PLAN step 7, or file a perf backlog item.
- **Disposition:** direct fix to the records (and backlog if task 7 is not to carry it).

### 6. D-N6QU5CUSP5XM562R is partly superseded by D-XBNNKJR7UBBUIRZK without a cross-reference
- **Kind:** records-vs-records
- **Sides:**
  - `.work/decisions/D-N6QU5CUSP5XM562R-*.md:18` says "Each client poses the strike from that age, so every client shows the same moment of it."
  - D-XBNNKJR7UBBUIRZK (and `capi/src/remotes.rs:8-11,145-160`): the own client never plays the echo of its own actor's last build; it plays from the click instead.
- **Wrong side:** D-N6QU, which now reads as universal.
- **Fix:** add a Consequence to D-N6QU: the own actor's strike is played from the click and its echo is ignored (D-XBNNKJR7UBBUIRZK), so on its own client "the same moment" holds only for others' strikes.
- **Disposition:** direct fix.

### 7. frames.sh's refresh gate ignores the presenting cost the ratio gate now allows for
- **Kind:** code-vs-code
- **Sides:**
  - `scripts/frames.sh:64` (`frames_present_allowance_us`) is added only to the ratio check in `frames_unsynced_gates` (`:313-325`).
  - The refresh check (`frames_unsynced_work_tenths` 8, `frames_unsynced_interval_tenths` 9, `:67-68`) requires interval ≤ 0.9 refresh whenever work ≤ 0.8 refresh.
  - L-OZNIB5CZTFPYQMXY measures presenting at about 1.1 ms on the Radeon. At 120 or 144 Hz, unthrottled work near 0.8 refresh plus 1.1 ms exceeds 0.9 refresh (for example 5.56 + 1.1 > 6.25 ms at 144 Hz). The run would then fail as "the wait on it was not turned off".
  - B-RETNLXFQNLMZ63M3's last note predicted this.
- **Wrong side:** the code, or else D-5Z5Q2DZOX7OJWKY5's scope should say the refresh gate is deliberately exempt.
- **Fix:** decide whether the refresh gate also takes the allowance. This is a measurement-validity policy, which the owner set for the ratio gate (light-frame-gate = measured-allowance). Then record it in D-5Z5Q and move the note out of B-RETNL.
- **Disposition:** call for the owner, then backlog.

### 8. "Other players' actors" wording survives where the own row is now included
- **Kind:** code-vs-code
- **Sides:**
  - Updated in range: `capi/src/settings.rs:144-147`, `core/src/content/client.rs:123` (`remote_actors`), `client/src/actors_scene.h:21` ("the players, this one among them").
  - Still says "other players' actors": `core/src/content/client.rs:125` (`remote_easing`), `:195` (`MAX_REMOTE_BLEND_PER_S`), `:200` (`MorkRemoteEasing`), and `capi/src/state.rs:106`.
  - Easing now applies to the own row whenever no first-person eye is given (`capi/src/remotes.rs:179-195`).
  - The type names `Remotes`, `remote_actors` and `remote_easing` now cover the own player as well.
- **Wrong side:** the unchanged comments. Whether the type names follow is a rename.
- **Fix:** reword the four comments now. Add a bullet to B-BCBM5NPZW5TPH7GH for the `Remotes`/`remote_*` naming.
- **Disposition:** direct fix (comments); backlog (rename).

### 9. B-AKJYSKDQR6PKSYQO states a stale actor count
- **Kind:** code-vs-records
- **Sides:**
  - `.work/backlog/B-AKJYSKDQR6PKSYQO-*.md:12`: "at most 35 actors a datagram (`MAX_ACTORS` … with pitch's 2 bytes)".
  - `core/src/protocol.rs:143-147`: the record is now 36 B and `MAX_ACTORS` is 31, at its assert's floor (L-LV4XWVD3MPHJB3NI).
- **Wrong side:** the record. Zero drift says counts belong to the enforcing file.
- **Fix:** drop the number and cue `protocol::MAX_ACTORS` and L-LV4XWVD3MPHJB3NI (no headroom for another actor byte).
- **Disposition:** direct fix.

### 10. slice/limits' cursor is stale, and two merges skipped the cadence line
- **Kind:** records-vs-records
- **limits:**
  - `.work/slice/U-X5SCOV2KF2G6VDXU-limits/STATE.md:23` says "Now task/trial-rungs fixes the two defects…" and lists the view and players trials on the Radeon as left to do.
  - trial-rungs was merged and closed (f245969e, 080b95fa), and both trials ran on the Radeon (`STATE.md:42`).
  - Next (`:49-51`) is empty, though the slice has no open child.
  - What is actually left: the actors trial on the Radeon, the owner's machine, `harness trial compare`, and the drive-calls/2026-12-10-trials answers.
- **Cadence:**
  - `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md`'s log lines for the kit merge and the first-person merge lack "merge n of 3 since the review at 9a204938", which AGENTS.md:63-64 requires.
- **Wrong side:** the records.
- **Fix:**
  - Rewrite limits' Plan sentence and fill its Next with what is left.
  - Add the missing merge counts (2 and 3 of 3) to the project log when this review's line is written.
- **Disposition:** direct fix.
