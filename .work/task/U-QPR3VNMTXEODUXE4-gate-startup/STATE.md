---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'A server, a headless player or a windowed client that fails to start inside a stamped run (frames.sh''s frames_run, ui-screen.sh, play.sh''s shot) reaches the gate''s verdict: on a quiet host the run fails with the startup''s status, on a loaded one it is void (exit 3); scripts/measure-test.sh proves each kind of failure in each of the three callers, both ways'
  - Such a run's stamp is ended, as drawing nothing (headless), even when an earlier run left a client log naming a GPU; nothing between a stamp's begin and its end exits the script
  - server_start and player_join return their failure rather than exit, so an unguarded call still ends its script; frames.sh, ui-screen.sh and play.sh carry the run's status through server_end, `harness stamp-end` and budget_run_verdict the same way, and play.sh keeps no `${render_path:-}` guard
  - '`env -u MORK_OUT mise run check` and `mise run test` pass on the final commit, and a pi review''s findings are answered'
---

# task/gate-startup

## Purpose
A measured run that fails to start its window, server or player meets the gate (D-V5L3RY3OGNJDL3DT) like any other failure, so a host that became busy reads as void and a quiet failure as failed, with the run's stamp always ended.

## Scope
In:
- env.sh: window_client empties its log and forgets render_path before its first return; server_start and player_join return their failure, stopping what they started, instead of exiting.
- frames.sh's frames_run, ui-screen.sh and play.sh's shot: a startup failure is the run's status, carried through server_end, `harness stamp-end` and budget_run_verdict; frames.sh's sync-word check, and everything else that can end a run, comes before its stamp begins.
- Tests in scripts/measure-test.sh, per AGENTS.md's "Adding a test" (glue, no server).

Out:
- One server helper for every test script (B-MAD5VM4UTP2MHXDP, absorbed by harness step 2, B-TFJJWMMNKLCORSTS): server_start stays the helper it is; client-test.sh's start_server and window-ui.sh's serve are untouched.
- Runs that keep no stamp (pitch.sh, walkers.sh, action.sh, first-person.sh, window-*.sh): an unguarded call still ends them as before.
- Signals ending a stamped run.

## Context & constraints
- D-V5L3RY3OGNJDL3DT: a run that measures is judged void before it is judged failed, through one gate; each stamped script ends its server and its stamp whatever its client did.
- D-C7EIVDWGT2AQC2Z7: the shell hands the harness whether a run measures; the harness judges.
- `harness stamp-end` (tools/harness/src/verdict.rs `stamp_end`) stamps a failed run headless unless its client log names a GPU, so a log an earlier run left would lend that run's GPU.
- L-TSIMH6QKPPX4B5AW, L-EDMZOHMXVC3V3ADM: tests end no real stamp and judge stamps with fixed ticks.
- A function called where its failure is handled (`f || status=$?`) runs with errexit off throughout, so a helper that returns its failure guards each step itself.
- harness-step1 merged (1befd840), as B-QCG4VN2KZZ4TX5TD waited for; B-MAD5VM4UTP2MHXDP is still open, and returning a failure fits its one helper.

### Origin
Promoted from backlog: B-N5VB6TBGRMRESOSF A window that fails before its client starts is judged by the gate. Folded in: B-QCG4VN2KZZ4TX5TD A server or player that fails to start inside a stamped run is judged by the gate (same contract and call sites).

### Why
window_client (scripts/env.sh) returns before it sets render_path or writes its log when content is missing or the display will not wake. frames.sh and ui-screen.sh then die on the unset variable with the stamp unended; play.sh's shot stops on a missing log, or stamps the GPU line of an earlier shot's log. D-V5L3RY3OGNJDL3DT has the verdict come before the client's failure, and the harness's stamp_end already stamps such a run headless.

D-V5L3RY3OGNJDL3DT has a measured run's verdict come before its client's or server's failure, but env.sh's server_start and player_join exit 1 once the stamp has begun, so a startup timeout on a host that became busy is a plain failure with an unfinished stamp, never void. The same path runs through frames.sh (its sync-word check too), ui-screen.sh and play.sh's shot.

### Notes
- window_client sets render_path empty and truncates its log before its first return; play.sh drops its `${render_path:-}` guards, so the three callers read alike. Tests: a failed wake with no log, and with an earlier log naming a GPU, both reach the verdict stamped headless. From overarching review 21.
- server_start and player_join return their failure instead of exiting (an unguarded call under set -e still ends the script). frames.sh, ui-screen.sh and play.sh's shot carry it as the run's status through server_end, `harness stamp-end` and budget_run_verdict. frames.sh's sync-word check moves before the stamp begins. Tests prove a quiet startup failure fails and a loaded one is void. From overarching review 20.

## Next
Execute: env.sh's helpers, then the three callers, then measure-test.sh's cases.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 B-QCG4VN2KZZ4TX5TD folded in
- 2026-12-11 phase initialize → execute
