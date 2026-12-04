---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - On join the server announces build id, protocol version, worldgen version, both content identities (D-2SMYAVH65PNJUJ37) and the pack list; what a build id is, and whether its mismatch refuses, is recorded as a decision
  - A client of another protocol version is refused with a reason the player sees, not a connect failure (review F7)
  - Refusals reach the client through the view as codes whose text comes from content; the core's fixed-size last-error lands if a call needs detail (B-CIGVZOGUCJ4RVU6V's first item)
  - The world drops its stub announcement and the session block is sized from the real one (D-VJ4AJBXXRDPTBKNA)
  - Scenario tests cover a match and each kind of skew and refusal, in the suite within its budget
---

# slice/handshake

## Purpose
A client and server agree on build, protocol, worldgen and content before play, and a player told no learns why

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-2L4LMHKG57WACNU5 Refuse version skew with a reason the player sees

### Why
The protocol version travels only in ALPN, so a skewed peer looks like an unreachable server, and refusals arrive through the view with no channel for a reason; criterion 4 asks for a message, and slices 9 and 11 need the same path. Review F7 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

### Notes
For slice 5a's handshake: version in Hello and Welcome or the ALPN alert mapped to its own failure; refusal codes in the view with text from content. Folds in B-CIGVZOGUCJ4RVU6V's last-error item.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Merged as 39f426e (16dc72d, e24103b, 827a15d, 80fd765); mise run check and test pass on main, the suite 24 s of 120 s. Stamped rob1 client-test (80fd765405) passes: clean, conditioned, refused (structural skew, server logs declined 1 with its reason and the client logs the server's build and packs), crash-log and abrupt ends, on linux and asan; rob1 world passes at 827a15d. server/tests/handshake.rs covers a match, protocol skew from a raw Hello, worldgen, structural and full-digest skew, declines from either side. The stub announcement is gone; the session block is sized from the real announcement (core/src/session.rs#footprint). Two Opus reviews: the second found the join split right; its last items fixed in 80fd765.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a build id is told, never judged → D-SD7M4DRPYS7VCG7N
- [x] decision: a join is admitted only after both ends judged the other; refusals are codes with text from client content → D-HH3NYQT5LVTDT3SP
- [x] decision: peer-shared content is a type; pack names stand in for pack contents until 5b → amended D-2SMYAVH65PNJUJ37
- [x] learning: cbindgen exports only capi literals → L-MBYDBFPQBMMOMQMV
- [x] backlog: bound the join with a deadline and a connection cap → B-NQ3YZEI32CKFWL4S
- [x] backlog: shared content identified by construction → B-GE4IO7DBECSNTNTK
- [x] backlog: measure the handshake's bytes and connect time → B-HJKT3FBRVACT5PKE
- [x] backlog: tools/assets duplicates AssetsContent → B-PNP4AKH5PAA6JZVW
- [x] process: a coder used sed once against the owner's rule and said so; the review caught stale comments from it. Briefs already forbid it; nothing to change.
- [x] perf: done — the join allocates nothing before Join, and the build id no longer recompiles the core on every edit. Not done — the join's bytes and time are not measured since the split (B-HJKT3FBRVACT5PKE); a join that never completes holds a connection (B-NQ3YZEI32CKFWL4S). No hot path changed.

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 phase execute → finalize
