---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - Until mork_core_check_digest agrees, the six handle-less calls that take or fill a header struct (load_settings, load_ui, footprint, init, mork_position_moved, mork_position_to) return DigestMismatch; a test in a binary of its own shows it in a process where nothing agreed
  - MorkConfig loses api_digest; the clients and c_api helpers call the check once; D-MCHY5XMDLE43RFHO and D-WAITJHUJJGGWCIPM reworded
  - mise run check and mise run test pass
---

# task/digest-gate

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-C6EJZ6AML45FFXBQ A digest gate: the core refuses header-struct calls until the digest was agreed

### Why
The digest's second check (MorkConfig::api_digest) covers only footprint and init, so a client that skips `mork_core_check_digest` still fails open at load_settings, load_ui and mork_position_* (content_footprint takes a core handle, so only init reaches it). A gate would make the first check the only one, and binding.

### Notes
- Shape: the core remembers in one process-wide atomic that the digest was agreed and refuses every call that takes or fills a header struct until it was; MorkConfig loses api_digest. The gate lives in ffi.rs, so Rust tests that call state:: directly are unaffected; the c_api.rs helpers call the check once; the refusal test goes in a test binary of its own (it needs a process where nothing agreed yet). Cost: the atomic, and rewording D-MCHY5XMDLE43RFHO and D-WAITJHUJJGGWCIPM.
- Owner's call, asked again on drive-calls/2026-12-11-open-calls (dert shelf), question digest-gate; gate-now recommended. The first sheet was withdrawn as stale. From task/digest-first (U-LFPRWWSALH4KQ3K6).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-11 phase initialize → execute
