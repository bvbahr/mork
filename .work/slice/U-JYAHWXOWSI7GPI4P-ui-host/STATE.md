---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The client runs UI scripts in Luau on their own thread, returning a data tree the C side lowers into a bounded draw list (D-XWZZ4ZLC54CTEBWR), ported from spike/ui and held to its tests; the spike is deleted and its records repointed
  - 'The base UI ships as a mod from content, its script found and handed over by the core: one screen for connecting and every refusal reason the handshake produces (D-HH3NYQT5LVTDT3SP), with retry and quit; the screen''s text is content. The trust prompt is 11a''s, which brings the core''s prompt path'
  - Luau and Dear ImGui build pinned in the client's Linux, ASan and Windows builds
  - The allowlist holds only what that screen uses, and the spike's adversarial checks (runaway, memory, forbidden globals) hold in the client's test suite (B-OTZWME4ZA6AUNRJY)
  - The UI host allocates only from its own block after start, sized by its footprint (D-VJ4AJBXXRDPTBKNA), and the UI system stays under 3 ms p99 of main thread in rob1's synced frame run with the screen up
  - mise run test passes in budget, with a scenario that drives the screen through connecting and a refusal; shots of connecting, each refusal and play with the screen hidden for the owner
---

# slice/ui-host

## Purpose
The Luau UI host enters the real client with one screen, so the base UI is a mod from here on and no C screen is written to be thrown away

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-E22JOKLODDRRMYLI Trim the UI allowlist to what the screens use, each opening with its reason

### Why
TODO: the need or problem, and who has it.

### Notes
For the UI host slice, per D-XWZZ4ZLC54CTEBWR: start from the probe's allowlist (spike/ui/src/luau_env.c), cut every built-in no screen uses (patterns first), and write each kept name's reason beside it. Owner: least privilege, opened only for a good reason.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Luau host on its own thread, data tree lowered to a bounded draw list: ui-test 372 checks on linux, 375 under ASan+UBSan, 372 on windows under wine; the spike's hostile cases ported (runaway, hang abandoned, memory, DAG walk, forbidden globals) plus command_flood; spike/ui deleted, records repointed.
- Base UI is a mod: the core resolves content/ui's script and limits from ui.json and hands over the bytes; text from refusals.json, look from ui.json's look section. window-ui.sh drives refused, retry, refused, quit against a skewed server. Shots (connecting, structural/full-content/server-full refusals, failed, play hidden): http://192.168.9.21:8766/_/s/isalcdztup ; logs: http://192.168.9.21:8766/_/s/nyxuxkw46j
- Allowlist: only require (returning {}), read-only globals, no string metatable; test_builtins refuses all 101 Luau builtins with the exact nil error; luau-analyze (pinned) passes the base mod strict and rejects 4 bad scripts; types.luau checked against the client's names both ways.
- Memory: 0 allocations over 400 frames after start under ASan; UI block frozen at 12.97 MB; ImGui allocates from the pool. rob1 ui-screen run at 4afeb47 (load 0.06/0.18, VERDE, :0): UI main thread p99 184 us with the refusal screen up 607 frames (budget 3 ms), whole frame p99 0.71 ms; play run with the screen hidden p99 97 us.
- Review: Opus review found a draw-list overflow (fixed, H1) and 4 mediums (fixed); Opus verify review at the branch tip: merge, lows only (B-XEFXTFTCX2Y63TAX). mise run test on the branch 51 s of 120 twice.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: an ImGui window moves for a frame or two after it appears → L-VQUQGAEQS4P3WFES
- [x] learning: gcc's libasan hooks have no header → L-BFX37SMCV4W34GRO
- [x] learning: luau-analyze and union return types → L-QFXQO7FVRYRW3G25
- [x] backlog: shots of the protocol and worldgen refusals → B-HB433MRVUFQ6KDI7
- [x] backlog: the final review's lows, TSan, script reload, per-category memory → B-XEFXTFTCX2Y63TAX
- [x] backlog: B-OTZWME4ZA6AUNRJY's hardening is done here; dropped, its untried per-category limits carried into B-XEFXTFTCX2Y63TAX
- [x] commit: a shot waits for the UI to show the visit as it stands; a click on quit exits 0; a draw list is copied out before its host stops; a shrink in place unpoisons before a grow copies it
- [x] perf: done: UI main thread p99 184 us on rob1 with the screen up (97 us hidden) against 3 ms, the ui-screen run standing in deploy, no allocation after start proven under ASan, block fixed at start. Not done: a script that works every frame, Windows timing (coarse ticks). Gaps: both in B-XEFJO63PLFZXO4AF, marked performance work

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 Narrowed after reading: the trust prompt moves to 11a, which brings the core's prompt path; Luau and ImGui building in all three client builds made explicit
- 2026-12-04 phase execute → finalize
