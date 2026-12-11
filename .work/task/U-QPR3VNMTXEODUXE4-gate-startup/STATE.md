---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'A server, a headless player or a windowed client that fails to start inside a stamped run (frames.sh''s frames_run, ui-screen.sh, play.sh''s shot) reaches the gate''s verdict: on a quiet host the run fails with the startup''s status, on a loaded one it is void (exit 3); scripts/measure-test.sh proves each kind of failure in each of the three callers, and each caller both quiet and loaded'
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
Reported to the lead; the Harvest items and the merge are theirs.

## Evidence
- scripts/measure-test.sh's seven startup cases (`started`) pass: the shot (display quiet, server loaded), ui-screen (server quiet, display loaded), a frame run (seat quiet, server loaded, display quiet). Each wants exit 1 quiet and the void line and exit 3 loaded, the line its own start says, and its stamp ended as `ended with status 1` with no GPU and no render path, though every client log named a GPU before the run.
- Negative controls: on the scripts of e6bb97da all six first cases fail (wrong exit, no void, stamp not ended or ended naming the earlier GPU), taking 35 s for the ten-second waits on a dead server; with window_fresh keeping its log, all seven fail as naming a GPU.
- Cost: the seven cases take about 1.3 s of measure-test.sh on the loaded build host.
- pi review (anthropic/claude-fable-5-2): no Must; its six Shoulds fixed (ui-screen's frames checked before the stamp, world.sh's content_dir before its stamp, a frame run's window case, each case's own start line, every client log seeded with a GPU, the guard comments made true), and its nits (play.sh prints its log after stamp-end as the others do, server_end's wording, frames_seat keeps player_join's status, the header).
- On 9c711e1e, clean tree: `env -u MORK_OUT mise run check` passes (22 s of its 60 s budget) and `mise run test` passes (90 s of its 151 s budget; measurement glue 9 s).
- Second pi review: merge, no Must; its two nits fixed in 9c711e1e.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: no game performance surface: the change is the measurement glue's handling of a run that does not start, which moves no figure, so no measured run was taken. The suite gains seven script runs of stand-ins in measure-test.sh, about 1.3 s on the build host (Evidence); no gap left.
- [x] decision (applied to D-V5L3RY3OGNJDL3DT on main): D-V5L3RY3OGNJDL3DT's Consequences gain that nothing ends a stamped script between its stamp's begin and end: server_start, player_join and window_client fail rather than exit, and window_fresh leaves a run whose client never ran stamped as drawing nothing; refs env.sh#server_start, env.sh#window_fresh (the lead's edit on main).
- [x] learning (L-PSOF5UMZYB7BAXGD): a bash function called where its failure is handled (`f || status=$?`) runs with errexit off throughout, under set -e and inherit_errexit alike, so a helper meant to return its failure guards each step itself (server_start's content_dir, frames_seat's player_join).
- [x] backlog (noted on B-MAD5VM4UTP2MHXDP): B-MAD5VM4UTP2MHXDP's one server helper: client-test.sh's start_server and window-ui.sh's serve still wait the full ten seconds on a server that died; server_log_address stops at once when given the server's pid, which the one helper would pass (a note on B-MAD5, the lead's).

## Log
- 2026-12-11 initialized
- 2026-12-11 B-QCG4VN2KZZ4TX5TD folded in
- 2026-12-11 phase initialize → execute
- 2026-12-11 env.sh's startup helpers fail rather than exit; frames.sh, ui-screen.sh and play.sh carry a startup failure to the verdict
- 2026-12-11 pi review answered; criterion 1 says what the cases prove: each kind in each caller, each caller both ways
- 2026-12-11 second pi review: merge, no Must; its two nits fixed (world.sh's log print guarded inside its stamp, ui-screen.sh exits with the server's status)
- 2026-12-11 phase execute → finalize
