---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The scenarios judge the first frame against 3 s as a budget entry, recorded and compared run to run
  - On the owner's answer, the budget judges the client's own span to its first frame, the GPU's wake neither in it nor judged, with the whole span from launch reported beside it
  - Launch-to-first-frame is split into its phases on the reference machine across at least three judged runs
  - The split is on a sheet for the owner, with a recommendation checked against the code
  - mise run check and mise run test pass
---

# task/first-frame

## Purpose
The client takes 4.33 to 4.40 s from launch to its first frame against the 3 s D-CBCY4M2MH23FPM7A sets, which no budget entry judges; the owner wants it judged and its time split before deciding (sheet scenario-breaches, first-frame: judge-and-find).

## Scope
In:
- A `first-frame` budget in `tools/harness/trials.json`, judged on the unsynced frame part, read from the client's launch marks: on the owner's answer, its own span, sokol's window and context (where the GPU wakes) left out.
- The client's marks kept as figures of a part with a budget on a span timed once, except those that are already a budget's figure, so the store compares each phase run to run.
- The GPUs' runtime power state at each windowed client's launch, in its log.
- Marks for the phases the client did not yet time: process start to main, the settings load, sokol's window and context, the scene's build.
- Three judged runs of `scenarios` on the reference machine, and the phase split from them.
- The owner's sheet: fix a phase, move the budget, or accept.

Out:
- Shortening any phase: the owner's call on the sheet comes first.
- The budget's number, the owner's in D-CBCY4M2MH23FPM7A.
- The other breaches of the scenario-breaches sheet (join, system.max), units of their own.

## Context & constraints
- D-CBCY4M2MH23FPM7A: client to its first frame within 3 s, counted from a cold GPU as a player meets it, the GPU's wake started at launch beside the rest of startup.
- L-QJRSJPSAI3AV32QW: the reference machine's Radeon suspends after about 5 s idle; a cold GL context takes about 4.25 s, a warm one 0.11 s.
- The client already printed `launch-to-init`, the content's marks, `launch-to-init-end` and `launch-to-first-frame` (frames.sh requires each); the harness read only `connect-to-playable`.
- A span timed once a run is shown in the comparison, never flagged (store.rs `compared_as`), as the join is.
- Measured runs go through the gate and are void under load (D-V5L3RY3OGNJDL3DT); a deploy runs alone in its checkout.


## Next
The owner's answer is carried out on the branch; the lead edits D-CBCY4M2MH23FPM7A's startup clause on main, merges, and finalizes. For the owner's sheet, together: whether 3 s still fits a span of about 0.1 s, and that sokol's window and context span on a GPU already awake (0.28 to 0.34 s) is in no budget, shown in the marks but never flagged.

## Evidence
- Judged as a budget (criterion 1), as it stood at 3b6baa8a before the owner's answer (criterion 2 below changes what it reads and which marks are kept): `first-frame` in tools/harness/trials.json, 3,000,000 µs, D-CBCY4M2MH23FPM7A, on the frame-unsynced part, read from the client's `launch-to-first-frame` mark (`Kpi::FirstFrame`, tools/harness/src/trial/logs.rs); a mark the client cannot time is unjudged, a missing one breaks the instrument. The part's other marks are figures `<part>.<mark>` in seconds, recorded with each run, to be compared once an anchor is pinned (shown, never flagged, as the join is); parts whose budgets read no mark keep none, and the marks the KPIs read are their figures already (the review's fixes). The harness's tests judge a planted log within and over the budget and read every mark.
- The cold GPU is the part order's, not checked: each windowed client's log now opens with `gpus at launch:`, every render node's vendor and runtime power state (scripts/env.sh `gpu_power`; gpc21 reads `renderD128 0x10de active`). Judging first-frame by it was a Harvest item, dropped on the owner's answer: the wake is in no budget, so the line serves only the reported whole span.
- Phases (criterion 3): three `mise run deploy U-UMT4TEVV4P7YASYH scenarios` at 3b6baa8a on the reference machine (clean, powersave; quiet waits 46, 42 and 317 s, others 1.3 to 1.7 % of the CPU; none void): `20261211T112415Z-scenarios`, `20261211T113402Z-scenarios`, `20261211T114830Z-scenarios`. Each judged failed on `first-frame` (4.299, 4.299, 4.319 s over 3 s), as expected: this is the evidence, not a defect of the change; and on `join` (5.16, 5.21, 5.32 s, slice/test-shape's own). Recorded and compared, no anchor to compare against. frame-unsynced, ms, min to max over the three:

  | phase | marks | ms |
  |---|---|---|
  | process start to main (loading, linking) | launch-to-main | 6.7 to 16.1 |
  | options and settings | launch-to-main to launch-to-main-end (settings-load 0.17 to 0.64) | 0.4 to 1.6 |
  | sokol: window and GL context | launch-to-main-end to launch-to-init | 4,184 to 4,206 |
  | content: seed, footprint, load | content-* | 24.0 to 25.0 |
  | scene: world and actors' targets, pipelines, shaders | scene-build | 2.6 to 3.0 |
  | rest of init: sg_setup, GPU timer, UI, core, visit | launch-to-init to launch-to-init-end, less the two above | 54 to 61 |
  | first frame | launch-to-init-end to launch-to-first-frame | 10.0 to 11.5 |
  | total | launch-to-first-frame | 4,299 to 4,319 |

  Connect is no phase of it: the visit connects after init and the first frame does not wait for it. The same runs' frame-players, which follows frame-unsynced with the GPU awake: window and context 278 to 339 ms, total 0.46 to 0.60 s; frame-eyes and ui-screen, cold again, 4.73 to 4.77 s and 4.32 to 4.36 s.
- Finer, as one phase holds 97 %: on the reference machine under its measurement lock, opening the Radeon's render node while it read `suspended` took 4,066, 4,101 and 4,094 ms, a second open 0.05 ms (autosuspend 5,000 ms, kernel driver radeon). The window and context phase is the kernel's resume of the GPU, about 4.1 s, and 0.1 to 0.3 s of sokol making them (the subtraction across measurements, and the awake part's 278 to 339 ms); the client's own work is about 0.1 s in all, so no client change meets 3 s from a cold GPU. A wake started at launch, as the decision has it, would overlap only what runs before sokol (0.4 to 1.6 ms) as the code is, at most the client's 0.1 s with init reordered so that what needs no context (core, content) runs before sg_setup.
- Sheet (criterion 4): drive-calls/2026-12-11-first-frame on the dert shelf. Its recommendation was checked against the code through pi (anthropic/claude-fable-5-2): it holds; the check's fixes are in the sheet: pinning and the daily run said as store.rs does them, the early wake shown as unable to change the answer, 4.5 s's and the awake count's margins given, and an option added for a budget on the client's own span.
- Check and suite (criterion 5), gpc21: `env -u MORK_OUT mise run check` passes (35 s of 60); `mise run test` passes, 93 s of 151, no rerun. After the review's fixes: check passes (22 s), the suite passes (84 s), no rerun; the harness's 99 tests pass.
- CI 48780073753 passed on the branch tip 063b2062, linux and windows.
- Check and suite on the owner's answer, gpc21, clean tree at 7cb064a9: `env -u MORK_OUT mise run check` passes (40 s of 60); `mise run test` passes, 87 s of 151, no rerun, unmeasured; the harness's 115 tests pass. After the lead's review, clean tree at 6f3616e0: check passes (27 s of 60), the suite passes (89 s of 151, no rerun, unmeasured). CI is the lead's to dispatch on the tip.
- The owner's answer (criterion 2): `first-frame` is now the client's own span, `launch-to-main-end` plus `launch-to-first-frame` less `launch-to-init` (tools/harness/src/trial/logs.rs `own_first_frame`), still 3,000,000 µs in trials.json, judged through the same `Kpi::FirstFrame` and budget path. Why this measure: the marks bracket sokol's window and context exactly, and the wake falls inside that span (the render node's open alone took 4.1 s); no client mark lies inside sokol to say when the GPU was ready, and timing one would mean waking the GPU ourselves before sokol, a Linux-only mechanism measuring the wake only to subtract it. The span also leaves out sokol's making of the window and context on a ready GPU (278 to 339 ms in frame-players), which the marks cannot part from the wake; it is sokol's and the driver's, not the client's. The whole span from launch stays a figure, `frame-unsynced.launch-to-first-frame`, kept now that a span budget keeps every mark but those a budget's figure is already (the join's). The harness's tests: the reference machine's marks read 98,785 µs, the same with the wake stretched to 20 s, and a scenarios run with that wake holds; marks all unknown are unjudged; one missing, some timed and some not, or marks out of order break the instrument.
- The KPI on the real runs: `harness scenarios judge` on copies of the three runs' logs (/scratch/agent1/mork/U-UMT4TEVV4P7YASYH/<run>, `<run>.judge.out`): first-frame 98,785, 114,357 and 113,631 µs, 3 to 4 % of 3 s, held; `launch-to-first-frame` reported at 4.299, 4.299 and 4.319 s; each still breaks only on `join` (slice/test-shape's). The first run with its frame-unsynced log's wake stretched by 16 s (`woke-long`): first-frame 98,785 µs, held, launch-to-first-frame 20.30 s reported. No measured run was taken: the three runs' logs answer it. The store's three claims keep `frame-unsynced.first-frame` as judged then, the whole span (4.30 to 4.32 s): a figure of another measure under the same name, compared against nothing as no main-line run or anchor holds it, and not to be compared with runs after this change.
- Review of the owner's answer: pi (anthropic/claude-fable-5-2), FIX FIRST on 8e64ff2b (/scratch/agent1/mork/U-UMT4TEVV4P7YASYH/review.out). Fixed: the run-holds test's tail restored to it from the new test (S2); scripts/scenarios.sh's and env.sh's comments no longer say a budget counts the cold GPU (S1); Scope and the old Evidence marked as superseded (S3); the store's old-measure claims noted (S4); marks some timed and some not now break the read, the context-before-sokol order tested, the consts' and `Kpi::mark`'s docs, and the client's comment at `launch-to-main-end` (N1, N3 to N6). Left: N2, a disordered mark reads as "the logs give no first-frame", the broken instrument's one message; M1, CI on the tip, needs the branch pushed, the lead's; S5 and S6 go to the lead and the owner in the report.
- The lead's review (pi, FIX FIRST): its S2, S3 and N1 to N5 fixed on the branch (the dropped Harvest item said with its reason, the awake context span in Next for the owner's sheet, the stretched-wake test asserting the whole span reported, wording in drawn's doc, scenarios.sh and own_first_frame's doc); S1 (D-CBCY4M2MH23FPM7A) and S4 (B-GFECP3LNSH53KGST) are the lead's on main.
- Review: pi (anthropic/claude-fable-5-2), FIX FIRST: its Must (CI) met by the run above; its Shoulds fixed in the code (one name a figure, the GPUs' state at launch logged, marks kept for the part a budget reads them in, the join's read explained, B-PYQWHCN7EXOY4HQR in Harvest) and on the sheet (the recommendation named, accept-3s's consequence, B-PYQW's recorded spread beside the margins, where the connect falls).

## Harvest
- [x] learning (L-QJRSJPSAI3AV32QW extended): the reference machine's Radeon takes about 4.1 s to resume from runtime suspend in the kernel alone (an open of its render node), so a cold first frame there is the GPU's resume, not the client; extends L-QJRSJPSAI3AV32QW.
- [x] decision (edited in the merge): D-CBCY4M2MH23FPM7A's startup clause, on the owner's answer: 3 s of the client's own span to its first frame, the GPU's wake neither in it nor judged, the whole span from launch reported; the wake-at-launch clause goes, as it rested on startup hiding a wake of 4.1 s behind 0.1 s of the client's work. The lead edits it on main from the text in this unit's report.
- [x] backlog (B-NWSQU4XXODI3LUZZ): a breach's said value prints in floating notation (`5.16342e+06 us over its 5000000 us`) for spans read in microseconds, the join's and the first frame's; `number` in tools/harness reads poorly past a million; two tests pin today's form (main.rs's test of `number`, and scenarios/mod.rs's first-frame breach).
- [x] backlog (dropped; the budget's number is B-4PXZ2KU6M54RGPJO, the owner's): close B-PYQWHCN7EXOY4HQR (bring the first frame under 3 s from a cold GPU): the owner left the wake out of the budget, and the client's own span is 0.10 to 0.11 s against 3 s; its first half, the context's creation marked apart, is done here.
- [x] perf: work done: the first frame judged on the client's own span and split on the reference machine (three judged runs taken earlier); no new measured run taken, as the three runs' logs answer the new span (0.099 to 0.114 s, held); not done: no phase shortened, none needs it; gap: none against the budget; the wake (about 4.1 s) and sokol's window and context (0.28 to 0.34 s on a ready GPU) are out of it by the owner's answer, reported in `launch-to-first-frame` and its marks, compared run to run once an anchor is pinned, never flagged.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 first-frame judged (3b6baa8a), three judged runs on the reference machine, the split on the owner's sheet; awaiting the owner
- 2026-12-11 pi's review fixed in the code, the records and the sheet; still awaiting the owner
- 2026-12-11 owner (chat, 2026-12-11, on the first-frame sheet): do not include or measure the GPU's wake; budget only our code, from when the GPU is ready
- 2026-12-11 first-frame judged on the client's own span, sokol's window and context left out; the backlog item to judge only from a suspended GPU dropped, as the wake is in no budget now
- 2026-12-11 branch CI 48797590967 passed (linux, windows); merged
- 2026-12-11 phase execute → finalize
