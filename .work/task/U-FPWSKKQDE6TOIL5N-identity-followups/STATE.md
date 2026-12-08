---
phase: finalize
parent: U-MMOSMXR34JPKLIJE
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - A join waiting on its gate when join_patience_ms runs out ends within the patience (seat_asked loops; withdraw's comment corrected), shown by a test
  - A key folder with loose permissions tells the player so on screen, not as a generic no-identity error
  - Key creation works, or says plainly why not, on a filesystem without Unix modes or hard links; the key is made under the pins lock
  - The client starts with a non-ASCII Windows user name (APPDATA read as UTF-8, wide API), with a test where one is possible
  - The known-servers screen can forget a server deliberately; the next join to it asks afresh; shots of the screen
  - CI (dispatched) is green apart from what task/green-ci fixes
---

# task/identity-followups

## Purpose
Close the identity re-check's four should-fixes and add the owner's 'forget this server' to the known-servers screen.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Worker applies the owner's two calls, CI, merge; then finalize this task and slice/identity.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Worker at 976f299: abf864f Gate::give_up replaces withdraw and seat_asked gives up on join_patience_ms (3 new gate tests); bc1a0de key made under the pins lock, temp file and rename, no hard links, KeyError::NotPrivate names the folder, Pins::forget (2 new trust tests); e3bf7af APPDATA read wide and converted to UTF-8 (Windows cross-build in CI passes); 96802c1 mork_core_init takes a reason buffer, C API 12, the client prints why the key cannot be used (to stderr: startup fails before UI), client-test.sh exposed-key scenario; 976f299 changed-key screen gains Known servers with Forget this server and Back, then a forgotten screen, next join asks afresh; mork_core_forget_server, MorkResult_Pins; window UI test clicks the whole flow. Locally on rob1: capi and trust tests, UI tests (431 checks), headless client test, window UI test (5 scenarios), fmt, clippy -D warnings, C lint, shellcheck pass. CI 47932810658: check and windows pass, test stopped at the known debug red before the C client suites. Merged main e5508b8 as 020c274, CI 47934579681 running. Shots on the owner's sheet /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/identity-forget/identity-forget.ask.json.
- Fable review of 976f299 (2026-12-07): merge after fixes. Sound: give_up cannot seat after a timeout or leak a seat (notify keeps a permit); key made 0600 under the lock, checked, renamed, temp removed on every failure, closed before rename. Must-fix: the new client scenarios never ran on CI (the run died at the known red). Should-fix sent back: a failed forget is invisible; forget blocks the frame thread on file I/O (move it to the runtime like pin and judge); header docs short of the public-contract standard (forget's BadArgument and states, init's why left unwritten); APPDATA has no test, argv and is_directory still ANSI (take them wide too); naming: the new screen reuses 'known-servers', intent verb 'servers', duplicate constant, stale comment and labels; nits incl. FOLDER_LOCK to keys.lock.
- Owner on /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/identity-forget/identity-forget.ask.json (2026-12-07): the changed-key, Known servers and trust screens look and read right; Forget this server needs no further confirmation (the screen is the deliberate step, the trust question after it the safeguard).
- CI 47934579681 at 020c274 (main merged): green; ok: exposed key named (linux and asan), ok: window UI forgot a changed key, was asked afresh and trusted, ok: window UI named a damaged known servers file; suite 109 s. Fixes at 9b6b361: 0fbd47c the Windows platform layer is UTF-8 throughout (argv via GetCommandLineW/CommandLineToArgvW in all three programs, is_directory and open_file wide, crash log path converted at install so the handler allocates nothing), client-test.sh non-ASCII player folder, opt-in wine APPDATA scenario (MORK_WINE=1, passed locally); 667993f keys.lock, gate docs; 9b6b361 forget runs on the runtime (view Forgetting, then Forgotten or Failed Pins; MorkResult_Pins removed), a failed forget shows the unusable screen naming the file (new window UI case, read-only folder), every why buffer written on every return (empty on success), forget's header lists states and results, stage and intent both known-server, one KNOWN_SERVER constant. CI 47937921547 at 9b6b361 green, all client and window UI ok lines, ui-test 431 and 434 checks; suite 120 s of 120. A Fable re-check is running.
- Fable re-check of 0fbd47c..9b6b361 (2026-12-08): merge after one small fix, no must-fix. Verified: forget vs join gated by between_sessions, double forget and forget under a join BadState, queue full leaves the view and keeps the button, VISIT_FORGET ends on exactly one of Forgotten/Failed, shutdown mid-forget safe, why written before every early return, crash handler allocation-free, CommandLineToArgvW lifetime, no ANSI calls left, known-server naming. Should-fix: S1 forget_server (capi/src/state.rs:988-997) keeps the view's trust and refusal against their docs (reset as connect does, assert in c_api); S2 MorkFailure::Pins doc too narrow, MorkConnState::Failed and MorkView.failure undocumented; S3 why-on-success tested for 2 of 5 calls; S4 VISIT_FORGET has no deadline or forgetting label (a held keys.lock leaves a dead button). Nits: ui_test_main.c:518,588-589 wording; D-4SQBHPR4NLSROU5T clause for why written always; pin LC_ALL=C.UTF-8 for the wine run.
- Re-check fixes at 6a9170c (main merged as 4bc0d6f): S1 forget starts the view afresh, trust None after Forgotten and failed forget (c_api); S2 failure docs; S3 why tests for load_settings, load_ui, content_load; S4 forget has the join's 30 s deadline, a forgetting stage with no button, retry waits for the core; nits; the non-ASCII folder folded into every visit (one server fewer). CI 47942012413 green, linux and windows, all client and window UI ok lines, ui-test 435/438 checks; suite 110 s. Merged to main as 3181748; main CI 47943664276 dispatched. Criterion 2 not met: the loose-permission reason reaches stderr only, not the screen; the worker is making the windowed client show startup failures.
- Startup failures on screen at 40d32ec: the UI opens before host_open, HostRefusal carries whether it is the key and the reason, crash log installed by both mains after the command line; stages key-unusable and not-started; window-ui.sh scenario ok and ui-test 450 checks; CI 47946849948 green, suite 106 s. Shot: key-unusable.png on the owner's sheet. Fable check: merge as is; should-fix: act() relies on a zeroed Visit (honour only Quit when unstarted); the reason can be cut at 1024 on screen, the bare 256 duplicates REASON_CAPACITY; docs say 'the core's words' for client literals; term collisions (HostRefusal vs the join refusal, unstarted vs not-started, UNUSABLE vs KEY_UNUSABLE); address empty at the new stages; window-ui.sh's ok line overclaims.
- Should-fixes at 303fb80 (main merged as aaf8d35): not_started_frame honours only Quit; the reason as lines split at '; ' and at the line limit (ui_tree_line_fits), one REASON_CAPACITY in launch.h sizing START_REASON_BYTES; docs say core's words or the client's; HostFailure / start_failure / fail(), 'not started' everywhere, KNOWN_SERVERS_UNUSABLE/_ADVICE; address documented empty at the new stages and not rendered; window-ui.sh's ok line says what it checks; ui-test 452 checks incl. a 1012-byte folder. CI 47951526376 green, suite 112 s. Merged to main as c94010a (main had only records since 3e691bb, so the branch's run covers it).
- Owner's calls 2026-12-08 (drive-calls/2026-12-08-startup-budget): unstarted-exit-status = nonzero (the windowed client exits nonzero after a not-started quit, as headless); startup-wording = content (each startup failure gets a kind and player wording in content, with advice where there is any; the C client names the kind, not the sentence).
- Owner's calls applied at 1f885ec: the window client exits 1 after a not-started quit (window_main.c's header, window-ui.sh client_ending); startup failure kinds key-unusable, no-memory, config-refused, core-not-started (StartFailure, MorkStartFailure, compile-time assert) with player wording in content/start_failures.json loaded like refusals.json (MorkText, MORK_TEXT_BYTES, check_player_text); one not-started stage; ui-test 475 checks. CI 47955007754 green, suite 112 s. Shot and wording shelved for the owner: /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/startup-wording/. Fable review running.
- Review should-fixes at 8ea4ac8 (main merged at 6391ec7): key_unusable true for every cause and on Windows, MORK_API_VERSION 13 with a doc on what bumps it, stale docs in ffi.rs/state.rs/c_api.rs, launch.h and ui_view_model.h say when the code is shown, HostFailure field host_failure, from_start's const fn note. CI 47957603289 green, suite 109 s. Shot key-unusable-4.png. Merged as ac4a77b.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a changed key stays a refusal; forgetting is a separate screen reached from it, never a one-click accept (D-PGXHPDFUMPM7NPDX)
- [x] decision: a key is made under the known-servers lock and placed by rename; a folder that cannot keep it private is refused, not worked around (D-K6VWB3WR6NTYIPVN)
- [x] decision: init says why it refused through a reason buffer, as settings loading does (D-4SQBHPR4NLSROU5T)
- [x] learning: a windowed client that only joins quits only when given --shot; without it a test hangs to its timeout (L-YRNJK3TXR3K7JSKU)
- [x] learning: --ui-shots names each shot after the stage on screen, so a before and an after need their own stages (L-G43VZPUGZADF4NJD)
- [x] backlog: startup errors such as an unusable key reach only stderr, never the screen (fixed at 40d32ec)
- [x] backlog: on Windows, is_directory (GetFileAttributesA) and the command-line arguments are still ANSI (fixed at 0fbd47c)
- [x] backlog: KeyError::NotPrivate has no test; it needs a filesystem without Unix modes (B-YPEDUSCGI6GHPFOL)
- [x] backlog: forgetting a server does blocking file I/O on the API thread (fixed: forget runs on the runtime)
- [x] perf: no cost to a join; the gate gains one wake when a join is put back; forgetting is a rare small write, on the runtime (closing commit)
- [x] decision: forget is a runtime command whose result comes back through the view, like pin and judge (D-2RXZUNKFSYXHM7PG)
- [x] decision: every C API call that takes why writes it on every return, an empty string on success (D-4SQBHPR4NLSROU5T)
- [x] decision: the client's platform layer is UTF-8 throughout and meets Windows only through the wide calls (D-CSBQZ7QMHLKMANLS)
- [x] learning: wine resets APPDATA, so a test sets it inside wine cmd /c (L-S4C73MZL6PXGSMAZ)
- [x] learning: env.sh sourced from sh -c derives another build folder, since the build id hashes the checkout path (L-VZFRS2LFXK5QTIMU)
- [x] backlog: the wine APPDATA scenario is opt-in, so CI does not run it (noted on B-62X67LUUJ2HQHUJN)
- [x] backlog: client-test.sh reads client-killed.log before the backgrounded client creates it (harmless cannot-open line) (noted on B-J4DBWMZU4UB7D243)
- [x] decision: a forget waiting on the player's files has the join's deadline and shows a forgetting screen with no button (D-2RXZUNKFSYXHM7PG)
- [x] learning: capi's c_api tests need a process each (nextest) now that their lock is gone (already D-LBWFFPODJ6TRMWGB)
- [x] backlog: no automated test of a forget that runs out of time (30 s) (B-YPEDUSCGI6GHPFOL)
- [x] backlog: crash handlers now install before the window and GL context; a driver installing its own at context creation would override them (none known) (noted on B-OYVBBPOAE3MX4GN2)
- [x] backlog: mork_core_init gives one result for every unusable key (readable by others, damaged, a folder that cannot keep it private); finer results would let content word each case (B-3AB3WB76CQYZ3UPO)

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-08 phase execute → finalize
