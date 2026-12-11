---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The scenarios judge launch-to-first-frame against 3 s as a budget entry, recorded and compared run to run
  - Launch-to-first-frame is split into its phases on the reference machine across at least three judged runs
  - The split is on a sheet for the owner, with a recommendation checked against the code
  - mise run check and mise run test pass
---

# task/first-frame

## Purpose
The client takes 4.33 to 4.40 s from launch to its first frame against the 3 s D-CBCY4M2MH23FPM7A sets, which no budget entry judges; the owner wants it judged and its time split before deciding (sheet scenario-breaches, first-frame: judge-and-find).

## Scope
In:
- A `first-frame` budget in `tools/harness/trials.json`, judged on the unsynced frame part, read from the client's `launch-to-first-frame` mark.
- The other client marks kept as figures of the part whose budget reads a mark, so the store compares each phase run to run.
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
Carry out the owner's answer: the first-frame budget is judged on the client's own span, timed from when the GPU is ready (the wake neither measured against it nor in it), as the 3 s D-CBCY4M2MH23FPM7A gives first frame; the cold total is no budget. Then the lead edits D-CBCY4M2MH23FPM7A and finalizes.

## Evidence
- Judged as a budget (criterion 1): 3b6baa8a. `first-frame` in tools/harness/trials.json, 3,000,000 µs, D-CBCY4M2MH23FPM7A, on the frame-unsynced part, read from the client's `launch-to-first-frame` mark (`Kpi::FirstFrame`, tools/harness/src/trial/logs.rs); a mark the client cannot time is unjudged, a missing one breaks the instrument. The part's other marks are figures `<part>.<mark>` in seconds, recorded with each run, to be compared once an anchor is pinned (shown, never flagged, as the join is); parts whose budgets read no mark keep none, and the marks the KPIs read are their figures already (the review's fixes). The harness's tests judge a planted log within and over the budget and read every mark.
- The cold GPU is the part order's, not checked: each windowed client's log now opens with `gpus at launch:`, every render node's vendor and runtime power state (scripts/env.sh `gpu_power`; gpc21 reads `renderD128 0x10de active`); judging by it is a Harvest item.
- Phases (criterion 2): three `mise run deploy U-UMT4TEVV4P7YASYH scenarios` at 3b6baa8a on the reference machine (clean, powersave; quiet waits 46, 42 and 317 s, others 1.3 to 1.7 % of the CPU; none void): `20261211T112415Z-scenarios`, `20261211T113402Z-scenarios`, `20261211T114830Z-scenarios`. Each judged failed on `first-frame` (4.299, 4.299, 4.319 s over 3 s), as expected: this is the evidence, not a defect of the change; and on `join` (5.16, 5.21, 5.32 s, slice/test-shape's own). Recorded and compared, no anchor to compare against. frame-unsynced, ms, min to max over the three:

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
- Sheet (criterion 3): drive-calls/2026-12-11-first-frame on the dert shelf. Its recommendation was checked against the code through pi (anthropic/claude-fable-5-2): it holds; the check's fixes are in the sheet: pinning and the daily run said as store.rs does them, the early wake shown as unable to change the answer, 4.5 s's and the awake count's margins given, and an option added for a budget on the client's own span.
- Check and suite (criterion 4), gpc21: `env -u MORK_OUT mise run check` passes (35 s of 60); `mise run test` passes, 93 s of 151, no rerun. After the review's fixes: check passes (22 s), the suite passes (84 s), no rerun; the harness's 99 tests pass.
- CI 48780073753 passed on the branch tip 063b2062, linux and windows.
- Review: pi (anthropic/claude-fable-5-2), FIX FIRST: its Must (CI) met by the run above; its Shoulds fixed in the code (one name a figure, the GPUs' state at launch logged, marks kept for the part a budget reads them in, the join's read explained, B-PYQWHCN7EXOY4HQR in Harvest) and on the sheet (the recommendation named, accept-3s's consequence, B-PYQW's recorded spread beside the margins, where the connect falls).

## Harvest
- [ ] learning: the reference machine's Radeon takes about 4.1 s to resume from runtime suspend in the kernel alone (an open of its render node), so a cold first frame there is the GPU's resume, not the client; extends L-QJRSJPSAI3AV32QW.
- [ ] decision: D-CBCY4M2MH23FPM7A's "the GPU's wake is started at launch alongside the rest of startup" rests on startup being long enough to hide the wake; it is about 0.1 s against 4.1 s. The owner's answer on the sheet settles the clause and the number.
- [ ] backlog: a breach's said value prints in floating notation (`4.29874e+06 us over its 3000000 us`) for spans read in microseconds, the join's too; `number` in tools/harness reads poorly past a million; two tests pin today's form (main.rs's test of `number`, and scenarios/mod.rs's first-frame breach).
- [ ] backlog: judge first-frame only from a GPU the client's `gpus at launch:` line shows suspended, unjudged otherwise, so a part order that changes cannot pass it on an awake GPU; needs the render node DRI_PRIME picks named in the line.
- [ ] backlog: B-PYQWHCN7EXOY4HQR (bring the first frame under 3 s from a cold GPU): its first half, the context's creation marked apart, is done here; its second, the wake started at launch, gains at most 0.1 s against a 1.3 s gap. Rewrite or close it on the owner's answer.
- [ ] perf: work done: the first frame judged and split on the reference machine; not done: no phase shortened (the owner's call); gap: launch-to-first-frame 4.30 to 4.32 s over its 3 s, held in B-PYQWHCN7EXOY4HQR until the owner's answer on the sheet.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 first-frame judged (3b6baa8a), three judged runs on the reference machine, the split on the owner's sheet; awaiting the owner
- 2026-12-11 pi's review fixed in the code, the records and the sheet; still awaiting the owner
- 2026-12-11 owner (chat, 2026-12-11, on the first-frame sheet): do not include or measure the GPU's wake; budget only our code, from when the GPU is ready
