---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Both clients compare the C API digest through a call that takes no header-defined struct, before any layout-dependent call (settings_load included)
  - A test shows a digest mismatch stops startup before the library writes anything
  - scripts/header.sh's generated comment says a client whose header carries a different digest gets DigestMismatch, and the generated header is regenerated
  - CI (ci.yml linux and windows) green on the branch
---

# task/digest-first

## Purpose
A client and a core whose C API digests differ must stop before either side reads or writes a struct the
other laid out, so the digest is compared first, through a call that takes only a number.

## Scope
In: `mork_core_check_digest` (capi/src/ffi.rs) over `state::check_digest`, the one comparison; both clients
and ui-test call it first (`client/src/core_digest.c#core_agrees`); a headless client built against a header
with another digest (`scripts/build.sh`, `client-other-digest`) driven by `scripts/client-test.sh`; the
generated header's comment and the docs that said "another header" or "at init".
D-MCHY5XMDLE43RFHO amended in this branch (the lead allowed it), so the record lands with the code.
Out: the gate alternative (the core refusing every struct-taking call until the digest is agreed), a
backlog item in Harvest for the owner.

## Context & constraints
D-MCHY5XMDLE43RFHO (the digest is the generated header's checksum), D-4SQBHPR4NLSROU5T (every fallible
call returns a code the compiler makes the caller read), D-3HPAQES75JLJC2T7 (the C API is a contract for
clients we did not write). Tests run on CI, not locally.

### Origin
Promoted from backlog: B-5SCMLIFP22EKLQDG Check the C API digest before the first layout-dependent call

### Why
A mismatched client and library must fail closed (PILLARS, D-MCHY5XMDLE43RFHO), but the digest is first compared at mork_core_footprint, after settings_load (client/src/launch.c) has already had the library write a MorkSettings laid out by the library's header into storage sized by the client's. Both clients load settings first (headless_main.c, window_main.c).

### Notes
- Overarching review 8, finding 1.
- Give the C API a digest check that takes no header-defined struct (a scalar), called before the first layout-dependent call; both clients call it first, and a test shows a mismatch stops startup before anything is written.
- Same pass: scripts/header.sh's generated comment says a client built against another header gets DigestMismatch; make it 'a client whose header carries a different digest' (review 8, finding 2).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review and integrate; the owner's call on the gate (Harvest).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Digest compared first, through a number: `mork_core_check_digest(uint32_t)` (capi/src/ffi.rs) over
  `state::check_digest`, `MORK_NODISCARD` in the generated header; `core_agrees` (client/src/core_digest.c) is
  the first statement of `headless_main.c#main`, `window_main.c#sokol_main` (before `settings_load`) and
  `ui_test_main.c#main`. Rust: `c_api.rs#the_digest_check_takes_only_this_cores_digest`.
- Mismatch stops startup before anything is written: `client-other-digest` (scripts/build.sh), the headless
  client compiled against a header copy whose digest is one more, linked with the same core; client-test.sh
  requires exit 1 and the mismatch line as its only words: the content folder does not exist, so a client
  that reached `settings_load`, the first call that has the core write a struct, would have said so.
  CI: "ok: another digest stops the client first" in both `client linux` and `client asan`.
- Generated comment: header.sh now writes "A client whose header carries a different digest gets
  MorkResult_DigestMismatch from mork_core_check_digest, which it calls first."; regenerated through
  scripts/header.sh (run locally, and by every build in CI).
- CI: runs 48209558996 (a3ef596) and 48213529791 (52252a2) green before the review's fixes; the run on
  run 48216929329 on 00cbf14, after them, green too. linux: check, test, pinned assets, scenarios run. windows: built, not run (CI only
  cross-builds; client-test.sh windows runs only under MORK_WINE=1).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-MCHY5XMDLE43RFHO amended in this branch: clients call `mork_core_check_digest` first,
  `MorkConfig::api_digest` is the second check; refs `capi/src/ffi.rs#mork_core_check_digest` and
  `client/src/core_digest.c#core_agrees`.
- [x] backlog (owner's call): a digest gate. The core remembers in one process-wide atomic that the digest
  was agreed and refuses every call that takes or fills a header struct until it was; MorkConfig loses
  api_digest. Why: the second check covers only footprint and init, so a client that skips the first
  call still fails open at load_settings, load_ui, content_footprint and mork_position_*. How: the gate
  lives in ffi.rs, so Rust tests that call state:: directly are unaffected; the c_api.rs helpers call the
  check once; the refusal test goes in a test binary of its own (it needs a process where nothing agreed
  yet). Cost: the atomic, and rewording D-MCHY5XMDLE43RFHO and D-WAITJHUJJGGWCIPM.
- [x] perf: no performance surface: one integer comparison per process start, and a second headless
  client compiled per variant (seven small C files, outside the test budget, which counts no builds).

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 `mork_core_check_digest(uint32_t)` added, `MORK_NODISCARD`, called first by both clients
  (`core_agrees`, before `utf8_arguments`, `options_parse` and `settings_load`) and by ui-test.
- 2026-12-09 footprint's comparison stays, as the second guard, and goes through the same
  `state::check_digest`, so the comparison is written once. Why it stays: the C compiler makes a client
  read a result, not make a call, so a client we did not write (D-3HPAQES75JLJC2T7) that skips the first
  check would otherwise get no refusal at all; `api_digest` is `MorkConfig`'s first field (a const assert
  holds it at offset 0), so the core reads it soundly whatever the rest of either header lays out, and a
  config that never set it carries 0, which no stamped library matches. Removing it would leave that
  client failing open; the stronger alternative, a gate, is in Harvest.
- 2026-12-09 the test is a headless client compiled against a copy of the header whose digest is one
  more, linked with the same core: client-test.sh runs it with a content folder that does not exist and
  requires that it exit 1 having said only the mismatch, so `settings_load` did not run. The missing
  folder is what makes it a proof: with valid content, a check placed after `settings_load` would pass.
- 2026-12-09 review (Fable) fixes: the player's-folder assertion dropped (a failing `settings_load`
  stops before init in any order, so it proved nothing); PILLARS.md and client-test.sh rewrapped;
  windows evidence says built, not run; D-MCHY5XMDLE43RFHO amended here; `core_agrees` moved to
  `client/src/core_digest.c`, which both clients and ui-test link, so ui-test no longer has its own copy.
- 2026-12-09 phase execute → finalize
