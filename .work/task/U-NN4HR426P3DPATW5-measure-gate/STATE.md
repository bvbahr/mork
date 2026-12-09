---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - budget.sh holds the one gate that asks budget_run_measures before a run waits for a quiet host (budget_run_wait) and before it is judged void (budget_run_verdict); frames.sh, ui-screen.sh, world.sh, play.sh's shot, bench.sh and bundle-run.sh go through it, and no script calls the wait or the verdict on its own say (frames_wait and frames_verdict are gone)
  - stamp-test.sh shows a run reclassified in a stand-in bundle-run.sh's measurements list change both its lock path (a wait that can void it, against the lock taken without one) and its verdict (void on a loaded stamp, against not judged)
  - bench and a shot on a display wait for a quiet host and are void (exit 3) by the same rules as world, before their client's or server's failure fails them (the server ended by env.sh's server_end, shared with frames.sh and ui-screen.sh); play.sh ends its stamp through budget_stamp_end, so a software shot whose stamp the machine refused passes, while a shot on a display with that stamp is void; a measured run on a composited display is void, and stamp-test.sh proves it
  - deploy.sh holds a run's logs to a complete stamp unless the target's answer in them, for that run by name, says it measures nothing (bundle-run.sh writes budget_run_measures' answer into run/); logs that did not come back still fail, and logs with no answer or another run's are held; stamp-test.sh shows the same refused stamp fail a measurement's logs and pass a software shot's
  - the headers of deploy.sh, stamp.sh, bundle-run.sh, world.sh, bench.sh, play.sh, ui-screen.sh, frames.sh and budget.sh, and the bench and shot mise tasks, say the gate as it is
  - stamp-test.sh passes locally with negative controls, shellcheck as check.sh runs it is clean, deploys of bench and of shot to the reference machine pass, and CI (linux, windows) is green on the branch
---

# task/measure-gate

## Purpose
Whether a run waits for a quiet host, is judged void and has its stamp verified by deploy is budget_run_measures' one answer, asked through one gate in budget.sh by every run, so that a change to bundle-run.sh's lists moves the lock path, the verdict and deploy's check together.

## Scope
In: budget.sh's gate (budget_run_wait and budget_run_verdict asking budget_run_measures themselves, the compositor reason with them), its use by frames.sh, ui-screen.sh, world.sh, play.sh, bench.sh and bundle-run.sh; bench and the shot judged void before their client's failure, with frames_server_end moved to env.sh as server_end; the target's answer carried back in the logs and read by deploy.sh; play.sh's stamp ended through budget_stamp_end; stamp-test.sh's cases; the scripts' headers and the bench and shot mise tasks.
Out: what counts as a measurement (budget_run_measures' lists, unchanged); budget_power for the starting profile and supply (B-AHDLGENGYCIIONZC).

## Context & constraints
This unit does both B-4CGACVPFSUQR2DTH (promoted) and B-G6JAVPO2P37ETLD6 (deleted in the opening commit): one gate decides the wait, the verdict and deploy's check. Started from origin/merge/batch35 (main plus task/shot-display, whose software shot measures nothing). D-I3IQ65MTM54VNXKW, D-4DCUEZRCVRYPM5K4, D-NBONQOCRU2UWE2FN and D-ZPKOLVF6FK4D3ZIK hold the rules; MORK_DISPLAY and MORK_SOFTWARE_RENDER reach a deploy's run only through MORK_DEPLOY_ENV, so only the target can answer whether its run measures.

### Origin
Promoted from backlog: B-4CGACVPFSUQR2DTH world.sh waits and judges without asking whether it measures

### Why
budget_run_measures is the one answer to whether a run waits for a quiet host and is judged void; frames.sh, ui-screen.sh and bundle-run.sh ask it, but world.sh calls budget_run_wait and budget_run_verdict on its own say. They agree while world is one of bundle-run.sh's measurements; a change to that list would leave bundle-run.sh taking the lock without the wait and world.sh still judging the run void.

### Notes
- From overarching review 16. Give the non-drawing runs the gate frames_wait and frames_verdict are, in budget.sh, so that B-AHDLGENGYCIIONZC's verdicts for bench and shot go through it too (after task/shot-display a software shot measures nothing). world.sh's header then says it by budget_run_measures, as frames.sh's does.
- stamp-test.sh: a run reclassified in bundle-run.sh's list changes both the lock path and the verdict.
- B-G6JAVPO2P37ETLD6 (Deploy fails a run that measures nothing for a stamp the machine refused): deploy.sh fails a run whose logs hold no complete stamp when its name is one of bundle-run.sh's measurements, but whether a run measures is budget_run_measures' answer: a frame run drawn in software measures nothing, and frames.sh lets it pass with a stamp refused for a governor or power line that changed, which deploy then turns from exit 0 into 1. The answer is the target's and comes back with the logs; logs that did not come back still fail. play.sh ends its stamp with stamp.sh end directly: end it as frames.sh does (budget_stamp_end). Update deploy.sh's, stamp.sh's and bundle-run.sh's headers. stamp-test.sh: the same refused stamp fails a measurement's deploy and not a software run's.


## Next
The lead's review and batch.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- stamp-test.sh passes locally under `flock -s` on rob1.lock (20 s). Negative controls, each a mutation of budget.sh, restored after: a verdict that judges every run fails 13 checks (the software shots, the evidence frame runs, world taken out of the measurements); a wait that waits for every run fails 7 (evidence and software runs, the evidence run's lock path, world taken out of the measurements); logs held to every run's stamps fail the software shot's logs; logs let off when they say nothing fail that case.
- `mise run deploy measure-gate bench` at 81826af3 on the reference machine: exit 0 in 105 s. The run waited 10 s for quiet (0.7 % under the lock), held the lock exclusively, and went through the new verdict ("other processes used 0.3 % ... during the run", governor powersave), which bench never had before; the logs brought back `run/measures` reading "bench measures", and deploy held them to bench.stamp (logs in the build's deploy/measure-gate-81826af3d2/bench). A first try failed before shipping on "stamp: the checkout is 8465f4b57a-…, no longer 8465f4b57a": STATE.md was edited during the build, not the code's doing.
- CI 48258106324 on 8465f4b5 (the code commit; later commits touch only this file): green, linux (Check, Test, Scenarios) and windows.
- After the review (7277c307): stamp-test.sh passes locally under `flock -s` on rob1.lock. Six mutations of budget.sh, restored after, each fail it: a verdict that judges every run (16 checks), a wait that waits for every run (7), logs held to every run's stamps (2), logs let off when they say nothing (2), an answer matched by any run's name (1), the compositor `case` dropped (4).
- `mise run deploy measure-gate shot` at 7277c307 on the reference machine: exit 0 in 159 s. The run waited 10 s for quiet (0.9 % under the lock), drew on the UHD 620 with render path "window on X display :0, mode 1920x1080 at 60.00 Hz; x11, compositor off, window manager KWin, window 1280x720", held the lock exclusively, and was judged after its stamp ended (0.7 % other load during the run, governor powersave) before "shot saved to"; `run/measures` came back reading "shot measures", and deploy held the logs to play.stamp (logs in the build's deploy/measure-gate-7277c30797/shot).
- CI 48261704837 on 7277c307 (the review's fixes, after origin/main's structural-split was merged in): green, linux (Check, Test, Scenarios) and windows.
- After main's doll-proportions was merged in (frames.sh's one conflict kept both: the watched player stopped, then env.sh's server_end): stamp-test.sh passes locally under `flock -s` on rob1.lock; a frames_held that passes every run fails it ("a frame run that shot no viewpoint exited 0, not 1"), so frames_held stays frames_gates' last gate behind the verdict. doll-grounded goes through the gate in frames_run as doll-close does, waited for and judged as a run that measures nothing; pitch.sh, which keeps no stamp, meets it in bundle-run.sh alone, as client-test.sh does (budget.sh's gate comment says so).
- CI 48264358569 on 97421b20 (main's doll-proportions merged in): windows green; linux Check green, Test failed on time alone, every check passing: "the suite but its drawn steps took 107 s of its 105 s budget" on a slow runner (build linux 119 s, 90 s on the branch's run before). Main's own batch38 run 48260931457 took 103 s of the 105; this branch's earlier runs 94 s (48258106324) and 101 s (48261704837); stamp enforcement, which carries this unit's cases, 12-15 s across them.
- Shellcheck as check.sh runs it (every executable under scripts, mise-tasks and the hooks folder, `-x --source-path=SCRIPTDIR`): clean.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-I3IQ65MTM54VNXKW's Consequences bullet that begins "Frame runs that measure" (line 38 on main at 9f32b31e) reads: "- Runs that measure (budget.sh#budget_run_measures: one of bundle-run.sh's measurements and, when it draws, not drawn in software) go through one gate (budget.sh's budget_run_wait and budget_run_verdict): the frame runs, ui-screen, world, bench and a shot on a display wait for a quiet host and are void, before their client's or server's failure is judged, on load during the run, an unverified stamp and, when measured, a governor other than powersave or, when they drew, a compositor on the display; evidence runs (doll-close, doll-grounded, pitch) and software-drawn runs (the frame runs and the shot alike, asked for by MORK_SOFTWARE_RENDER=1, env.sh's display_needed) are neither waited for nor judged. Deploy holds a run's logs to a complete stamp unless the target's answer in them says it measures nothing; logs with no answer are held (budget.sh#budget_logs_hold). The starting power profile and supply are not judged (B-AHDLGENGYCIIONZC)." Its refs gain scripts/budget.sh#budget_run_verdict and scripts/budget.sh#budget_logs_hold.
- [x] decision: D-4DCUEZRCVRYPM5K4's Consequences, last sentence ("A deploy's measurement on the target waits the same way: … is never void."), reads: "A deploy's run on the target goes through budget.sh's gate (budget_run_wait, given the target's lock): a measurement waits for a quiet target without the lock and then takes it, and a run there that measures nothing takes the lock exclusively without the wait and is never void." Its refs gain scripts/budget.sh#budget_run_wait.
- [x] decision: D-ZPKOLVF6FK4D3ZIK's Consequences gain, after "a run that measures nothing without the wait.": "Whether the run measures is the target's answer, written into its logs (budget.sh#budget_run_tell) and read by deploy, which holds the logs to a complete stamp unless the answer says the run measures nothing." Its refs gain scripts/budget.sh#budget_run_tell.
- [x] backlog: B-AHDLGENGYCIIONZC: title becomes "Refuse a measurement that started on another power profile or supply". Why becomes: "Every run that measures (scripts/budget.sh#budget_run_measures) is void on load, an unverified stamp and a measured run's governor, through budget.sh's gate (budget_run_wait, budget_run_verdict), but no run is judged on the power profile and supply it started with, so one taken at performance or on battery still passes as evidence for a budget. Every unit judges its performance on the reference machine's numbers (D-N7G7P7MV55V2NHX2); rob1's loaded runs showed the cost (L-KJ3JEKDUXOPNVGSC)." In Notes, the first paragraph's "and frame runs, ui-screen (frames_verdict) and world.sh now do the same, but bench and shot are not. Judge those two as the others are;" becomes "and every run that measures now does the same through budget.sh's gate (task/measure-gate);", and the third note's "Left: judging bench and shot by the load during the run (ui-screen already is, through frames_verdict), and budget_power for the starting profile and supply." becomes "bench and a shot on a display are judged on the load during the run through budget.sh's gate (budget_run_verdict; task/measure-gate). Left: budget_power for the starting profile and supply."
- [x] perf: no runtime code changed, so no frame, tick or memory cost moves; the gate changes which runs wait and are judged, not what they measure. Done: bench and a shot on a display wait for a quiet host outside deploy too and are void on load during the run, before their client's failure is judged, so their numbers no longer pass as evidence from a loaded host. Not done, gap left: budget_power for the starting profile and supply (B-AHDLGENGYCIIONZC).

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 the gate in budget.sh: budget_run_wait and budget_run_verdict ask budget_run_measures; frame runs, ui-screen, world, bench and the shot go through it; deploy holds logs by the target's answer (budget_run_tell, budget_logs_hold)
- 2026-12-09 evidence: CI 48258106324 green, bench deployed to the reference machine
- 2026-12-09 merged origin/main (batch35 landed), then structural-split; harvest lines checked against the records there
- 2026-12-09 the Fable review's M1, S1-S6 and N1-N5: bench and the shot judged before their client's failure (env.sh's server_end), budget_logs_hold by the run's name, compositor cases, headers and harvest reworded; the client-failure backlog line dropped
- 2026-12-09 merged main (batch37, then batch38's doll-proportions): frames.sh's conflict kept the watched player's stop and server_end; pitch and doll-grounded checked against the gate
- 2026-12-09 harvested: D-I3IQ, D-4DCU and D-ZPKO amended with refs; B-AHDL narrowed to the power profile and supply. perf: no runtime code changed; bench and a display shot now wait for a quiet host and are void on load
- 2026-12-09 phase execute → finalize
