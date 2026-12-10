# Overarching review 31 (2026-12-10), range 0dedbe83..a91dd630

## Dispositions
The lead checked finding 1's arithmetic: the maximum taken before interpolation is never below the maximum of the lights interpolated apart, and can be above it between voxels where two lights overlap. So the merged picture is never darker and can be slightly brighter, not exact.
- **1:** D-DM4O's and night DESIGN's exactness claims become "never darker, at most slightly brighter between overlapping lights' voxels" (fix/review-31). Whether that is acceptable is the owner's call on drive-calls/2026-12-10-review-31. A regression test of the sampling is a backlog item either way.
- **2, 3, 5, 6, 7, 8, 9, 10:** record and doc edits, made on fix/review-31.
  - 6: D-2A5W and D-DM4O are re-ranked `structural`.
  - 5: B-NQ3YZEI32CKFWL4S is dropped as delivered.
- **4:** a backlog item. The night allocation test observes a completed relight per transition instead of counting publications against the server's ticks. It is filed on fix/review-31.

## Findings

### 1. Should — CPU merging preserves voxel maxima, not necessarily the picture drawn apart
- **Check:** 1 — code against records.
- **Evidence:** D-DM4OXZNMGQ7R2LQA; `.work/slice/U-UPRHFJO5K7EPJW3G-night/DESIGN.md:330-336`; `core/src/replica/lights.rs:189-211`; `client/src/terrain.c:205-223`; `core/src/replica.rs:2959-3007`.
- **Wrong side:** the decision and DESIGN claim more than the implementation guarantees. Merging takes the maximum **before interpolation**; separate grids interpolate individually and then take the maximum. These operations do not commute.

  For example, four neighbouring samples from two same-colour lights can be:
  - A: `(6, 7, 5, 6)`
  - B: `(6, 5, 7, 6)`

  With interpolation fractions `(0.4, 0.4)` and the front voxel at the first sample, each separate light draws level 6. Their voxel-wise merged grid is `(6, 7, 7, 6)` and draws 6.48. These are compatible with two neighbouring point-light floods, not merely arbitrary invalid samples.

  The existing merge test proves the merged bytes equal voxel-wise maxima and their pooled copies. It does not prove the stated “nothing darker, nothing brighter” equivalence of the rendered picture.
- **Suggested fix:** record a backlog item for a merged-versus-separate sampling regression test and put the semantic choice on the owner's sheet. Either accept the conservative brightening and replace the exact-picture claims, or retain exact equivalence as a requirement and change the implementation. Do not silently treat the owner’s CPU-merging approval as approval of a different picture.

### 2. Should — Night’s parent record has not received glow-shade’s completion and evidence
- **Check:** 4 — docs against code.
- **Evidence:** `.work/slice/U-UPRHFJO5K7EPJW3G-night/STATE.md:42-43`; its `PLAN.md:24-25`; `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md:318`; `server/tests/night.rs:270-337`; supplied log entries `aa98af73`, `1b43fec7`, `a91dd630`.
- **Wrong side:** the parent records. Night still says no test on main counts the frame’s light feed and that glow-shade’s allocation test is “still to merge”. That test is now on main. There is no glow-shade Evidence entry carrying its review, CI, measured results, accepted memory growth and remaining performance gap into the parent.
- **Suggested fix:** directly update night’s Evidence with glow-shade’s completion and evidence references, including B-WW25B7AYDF52GNDP. Replace the stale allocation statement. Update step 3 to distinguish completed implementation from the remaining demo/manual/direction-review obligations; do not mark those obligations complete without evidence.

### 3. Should — The night plan still prescribes the GPU-binning alternative the owner rejected
- **Check:** 2 — records against each other.
- **Evidence:** D-DM4OXZNMGQ7R2LQA; `.work/slice/U-UPRHFJO5K7EPJW3G-night/PLAN.md:120`; its `DESIGN.md:643-646`; B-WW25B7AYDF52GNDP.
- **Wrong side:** the older plan and risk text. PLAN says a visible light-loop cost is handled by tile binning, and DESIGN’s risk section says slots will be binned by screen tile. The same DESIGN now describes the accepted CPU merge, and the decision expressly chooses it over GPU binning.
- **Suggested fix:** directly replace both stale prescriptions with cues to D-DM4OXZNMGQ7R2LQA and the accepted follow-up B-WW25B7AYDF52GNDP. Preserve the unresolved GPU-cost question without prescribing an already-rejected answer.

### 4. Should — The new allocation scenario also asserts worker throughput against a live server clock
- **Check:** 3 — code against itself.
- **Evidence:** `server/tests/night.rs:258-261`, `:289-302`; `core/src/replica/lights.rs:446-473`.
- **Wrong side:** the new test. After four walks of eight live server ticks, it requires at least four additional light publications. A worker’s completion rate is scheduler-dependent; updates can coalesce while a job is outstanding. Correct zero-allocation code can therefore fail because the server clock advanced while the client or its workers were delayed.

  This is not the generous wait guard. It is an additional throughput requirement inside a correctness/allocation assertion, newly introduced in this range.
- **Suggested fix:** backlog a small test correction: explicitly observe a completed relight for each relevant movement/load transition while keeping those pumps under the allocation counter. Keep only a hang guard around eventual progress. Publication-rate or latency requirements belong in the measured scenario. This finding does not review slice/test-shape’s unaccepted design.

### 5. Should — The handshake-deadline backlog item is already implemented
- **Check:** 2 — records against each other.
- **Evidence:** B-NQ3YZEI32CKFWL4S; D-KYR4DJWGXA6T6D4N; `server/src/session.rs:35-97`, `:139-173`; B-ZTT7WJAHJWZYXC5T.
- **Wrong side:** B-NQ3YZEI32CKFWL4S. It says the server waits indefinitely before Hello and Join and asks for content-controlled deadlines around them. `serve_session`, `join` and `content_stage` now provide those deadlines, and the decision was accepted in this range. The distinct remaining welcome-send gap already has B-ZTT7WJAHJWZYXC5T.
- **Suggested fix:** directly close/drop B-NQ3YZEI32CKFWL4S as delivered by content-fetch, retaining its completion reference. Do not merge the already-delivered work into the welcome-send item.

### 6. Should — Two decisions now describe subsystem contracts but remain ranked local
- **Check:** 1 — code against records, including decision importance.
- **Evidence:** D-2A5WZM4ZFZPHHUAU and D-DM4OXZNMGQ7R2LQA both omit `importance`.
- **Wrong side:** the records’ importance.
  - **D-2A5WZM4ZFZPHHUAU** is now relied on by shared habitus, camera/build reach, doll eye-height validation, spawn placement and join admission. It is no longer merely one spawn-value choice.
  - **D-DM4OXZNMGQ7R2LQA** determines the lighting subsystem’s buffer ownership, session footprint, publication semantics, C API live-slot meaning and GPU consumption. Reversing it entails coordinated changes across that subsystem.
- **Suggested fix:** directly re-rank both as `structural`, explaining what depends on them. Neither requires a cornerstone change.

### 7. Nit — Accepted owner calls still appear as pending in the durable decision and parent cursors
- **Check:** 2 — records against each other.
- **Evidence:** D-KYR4DJWGXA6T6D4N has `status: accepted` but its Why still says “Proposed until the owner answers”; `.work/slice/U-MXTSFWNDMKIC4E7Y-cache/STATE.md:60` still calls it proposed and content-fetch held; `.work/slice/U-LZQRHTQUBT7L3MAF-avatar/STATE.md:27,58,60` simultaneously describes first-person as held for five calls and records the implementation of those calls.
- **Wrong side:** the stale prose, not the accepted answers or code.
- **Suggested fix:** directly replace the pending wording with the accepted disposition and closure references. Historical log entries can remain historical; current Context and Evidence summaries should not continue presenting resolved gates as open. Cache also needs a current `Next` now that its final child has closed.

### 8. Nit — The hide-own decision invents a valid empty-hides doll case
- **Check:** 1 — code against records.
- **Evidence:** D-PHVFWONGEEIDBXX5, Consequences; `core/src/content/dolls/validate.rs:51-59`; `core/src/actors/doll.rs:559-589`; `core/src/actors/table.rs:639-642`.
- **Wrong side:** the record. It warns that a doll with an empty hides list would still be drawn whole. Such content is rejected: validation requires at least one hide, and asset resolution requires the eye’s bone to be hidden. The implementation’s mob/doll distinction therefore matches the valid content shapes today.
- **Suggested fix:** directly replace the hypothetical current limitation with the actual invariant: dolls require a validated hides list; mobs have none and are omitted from their own first-person view. Any future figure type must define its first-person treatment.

### 9. Nit — D-2A5W’s amended spawn description retains superseded and imprecise claims
- **Check:** 1 — code against records.
- **Evidence:** D-2A5WZM4ZFZPHHUAU, Decision/Why/Consequences; `server/src/actors.rs:145-155`; `core/src/movement.rs:273-308`.
- **Wrong side:** the record. It says the fallback moves “no farther than the box’s width”, whereas `search_columns` uses `2 * reach_columns(habitus) + 1`, bounded by seat spacing. It also retains the unconditional “A spawn column is a function of the seat, not of what stands there” immediately before explaining the content-dependent fallback.
- **Suggested fix:** directly replace the superseded sentence and cue `search_columns` for the precise bound rather than paraphrasing it as physical box width. Keep the reason: enough clearance to get past a body-wide pillar, without neighbouring seat searches meeting.

### 10. Nit — Review 30’s dispositions still describe its completed fixer as in progress
- **Check:** 2 — records against each other.
- **Evidence:** `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-10h.md:15-19`; milestone `STATE.md:57`; project `STATE.md:311-313`.
- **Wrong side:** the disposition section. It still says findings 1–6 and the nits are on an in-progress fixer, and treats CI at `0dedbe83` as the next record. The fixer merged at `6e748dfc`, its evidence landed, and the project records that main CI result.
- **Suggested fix:** directly reconcile each disposition with what actually landed or remains deferred. In particular, distinguish the allocation evidence subsequently supplied by glow-shade, the intentionally whole-file fixture key, the retained colour-only relight cost, and the owner-held judged-suite run.

## Holding

- **All six cornerstones were read in full.** The inspected paths preserve the platform/content boundary, C/sokol client and Rust shared-core split, authoritative server, declarative server-supplied content and client-local Luau UI, fixed-capacity lighting storage, and integer worldgen. This range adds no alternate single-player simulation path.
- **Review 30’s substantive fixes hold by inspection:** the C API description now uses the actual result and sequence types; camera-relative conversion occurs in C before floating-point use; unknown-kind lights are explicitly unlit with the owner’s acceptance recorded; figure-light assertions distinguish the lamp-lit carrier from the watcher; publication keeps the job’s colour with its grid; fixture-key intent is explicit; the stray-target test checks writes even when a target directory already exists.
- **The new allocation coverage exists:** the watcher scenario calls the pump, actor feed and light-slot read/acknowledgement under a counting allocator. Finding 4 concerns its additional timing dependency, not absence of that coverage.
- **Spawn admission and content mechanisms agree:** unavailable spawn locations return `None`; admission tries subsequent vacant seats and declines with `Full::Walled` only after exhausting them. The strike cap and fade values live in typed content.
- **Known performance gaps are not silently declared solved:** the carried-light GPU follow-up is B-WW25B7AYDF52GNDP and the walled-seat search cost is B-YIFTV4QNLUXLC2ON. The two-close-click swing ambiguity is separately recorded in B-AAVDLNVTO6BCGBSV.
- No commands, builds, tests or measurements were run. CI and merge facts above come from the supplied log and repository evidence. The unaccepted slice/test-shape design was not reviewed.

**Findings: 0 Must, 6 Should, 4 Nit.**
