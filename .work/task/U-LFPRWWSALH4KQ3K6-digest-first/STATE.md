---
phase: execute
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
and ui-test call it first (`client/src/launch.c#core_agrees`); a headless client built against a header
with another digest (`scripts/build.sh`, `client-other-digest`) driven by `scripts/client-test.sh`; the
generated header's comment and the docs that said "another header" or "at init".
Out: the gate alternative (the core refusing every struct-taking call until the digest is agreed), which
is in Harvest for the owner; the digest decision's text, which the lead edits on main (Harvest).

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
  `state::check_digest`, `MORK_NODISCARD` in the generated header; `core_agrees` (client/src/launch.c) is
  the first statement of `headless_main.c#main` and `window_main.c#sokol_main`, before `settings_load`;
  ui-test's `main` checks it first too. Rust: `c_api.rs#the_digest_check_takes_only_this_cores_digest`.
- Mismatch stops startup before anything is written: `client-other-digest` (scripts/build.sh), the headless
  client compiled against a header copy whose digest is one more, linked with the same core; client-test.sh
  requires exit 1, its only words the mismatch line (a missing content folder would otherwise have been
  reported by `settings_load`) and no player's folder. CI run 48209558996 (commit a3ef596): "ok: another
  digest stops the client first" in both `client linux` and `client asan`.
- Generated comment: header.sh now writes "A client whose header carries a different digest gets
  MorkResult_DigestMismatch from mork_core_check_digest, which it calls first."; regenerated through
  scripts/header.sh (run locally, and by every build in CI).
- CI run 48209558996 on a3ef596 and run 48213529791 on the tip 52252a2 (a doc comment rewrapped, the evidence above): linux (check, test, pinned assets, scenarios) and windows green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: amend D-MCHY5XMDLE43RFHO's Decision: "a client passes its MORK_API_DIGEST to
  `mork_core_check_digest`, a call that takes only that number, before any call that passes a struct the
  header lays out; a different digest is MorkResult::DigestMismatch. MorkConfig::api_digest, its first
  field, carries it again at footprint and init, the guard for a client that skipped the first call."
  Its refs gain `capi/src/ffi.rs#mork_core_check_digest` and `client/src/launch.c#core_agrees`.
- [ ] decision (owner): whether the second guard becomes a gate: the core remembers that the digest was
  agreed and refuses every call that takes or fills a header struct until it was (load_settings,
  load_ui, footprint, content_footprint, init, position_moved, position_to), and MorkConfig loses
  api_digest. One comparison, and a client that forgets fails closed before anything is written; the
  cost is process state at the API and a call order every Rust test of those calls must follow
  (only under nextest's process per test can a test show the refusal). Not done here: it changes the
  API's protocol, which is the owner's call.
- [ ] perf: no performance surface: one integer comparison per process start, and a second headless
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
  requires that it exit 1 having said only the mismatch, and made no player's folder, so neither
  `settings_load` nor init ran.
