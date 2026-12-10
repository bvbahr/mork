---
phase: finalize
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'every reason a join is declined for on main logs on both sides (server and client) what differed: the two digests or versions, and where known the content file, value or pack; the player''s on-screen text stays the plain one (D-WKXBE4UQWRSC7MZS); asset_pack_missing and content_unusable, which only cache task 5 sends, gain their detail there'
  - 'per reason, tests read the detail from both logs: across both real binaries where the reason can be produced between them (full_content, server_full); otherwise the server''s log against the client''s view in the Rust scenarios plus the client''s logging in its unit test (protocol_digest, worldgen_version, structural_content, which need another build or schema)'
  - CI green on both jobs on the branch merged with main
---

# task/decline-detail

## Purpose
A declined join tells the operator and the player, each in their own log, what differed, so either can find the
cause; the player's screen keeps the plain words for the reason (D-WKXBE4UQWRSC7MZS).

## Scope
In: one detail for every reason, made by the side that declines, carried in `Declined`, logged by both sides; the
server's log; the client's view and log line; the server-full causes; tests per reason; `client-test.sh` across
both real logs.
Out: task 5's own changes (`ContentMismatch`, the content stage, `mork_core_decline_join`); asset pack names in the
full-content detail (task 5 retires that reason and the announcement's asset packs).

## Context & constraints
- The detail is `protocol::MorkDeclineDetail`: a fixed field of printable ASCII, NUL-padded, made by
  `MorkDeclineDetail::of(format_args!(..))` without allocating; the decoder refuses any other bytes, as a peer's
  text goes into a log. `Declined { reason, detail }` changes the layout the ALPN names, so the ALPN moved to
  `mork/handshake3` with its pin, and the wire's golden pin moved (D-4AKEMTYWHOHIXSMO, D-4Y4EBIKXBMFBDA77).
- One mechanism: whoever declines makes the detail (`MorkAnnouncement::disagreement` and `::protocol_disagreement`
  for skew, both values named "client" and "server"; `server/src/session.rs#join` for a full server), logs it and
  sends it; the other side logs what it received. Task 5's `ContentMismatch` and its sent `AssetPackMissing` and
  `ContentUnusable` take the same path: a reason and a detail in `Declined`.
- The server's log is `ServerOptions::log`, a `fn(fmt::Arguments)`: the binary prints, the scenarios keep the lines.
  The client's core keeps the detail beside the announcement (`Shared::decline`) and shows it in
  `MorkView::decline_detail`; the C client keeps it in its output as `decline detail: ...`, never on screen
  (`client/src/visit_log.c#visit_log_declined`).
- A full server says which place it lacked: seats, the actor table or the characters (`gate::Full`), or that no
  seat came within `join_patience_ms`.

### Origin
Promoted from backlog: B-UOVBSSBHBHYQDJST A declined join logs its detail on both sides

### Why
The owner (declines sheet, 2026-12-09) wants a declined join to say in detail why, in the log, so the operator and the player can find the issue (D-WKXBE4UQWRSC7MZS).

### Notes
Each decline reason (protocol digest, worldgen version, structural and full content, asset packs, content unusable, server full) logs on both sides what differed: the two digests or versions, and where known which content file, value or pack. Lands with cache task 5 (content-fetch), which sends the decline, or before.


## Next
Review (pi), then merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
The client's log is the C client's output; its on-screen log is the part of it the visit shows
(`client/src/visit_log.h`). A declined join shows the plain words and keeps the detail unshown
(`visit_log_declined`), tested in `client/src/visit_log_test.c` (unit-test) for each reason a join is declined for
on main: the detail is in the output, whole, and in no shown line.

Per reason (`server/tests/scenarios/handshake.rs` unless named):
- full_content, server_full: across both real binaries, `scripts/client-test.sh`'s declined join and full server
  read the client's output and the server's log for the same detail;
- protocol_digest, both ways: `a_client_of_another_protocol_is_declined_by_the_server_at_its_hello` (the
  `Declined` a client of another protocol receives, and the server's line),
  `a_server_of_another_protocol_declines_a_client_that_speaks_ours`;
- worldgen_version, structural_content, full_content: `a_server_of_another_worldgen_version_...`,
  `a_server_of_other_structural_content_...`, `a_server_of_other_values_...` through `declined_for_server_skew`;
- server_full: `a_full_server_declines_a_join_...` (seats), `keys.rs#a_full_table_gives_a_new_player_...`
  (characters).
  These scenarios read the server's log and the client's view, which `visit_log_declined` logs as it stands. Across
  real binaries, protocol_digest and worldgen_version would need a build of another protocol or worldgen version,
  and structural_content a content set of another schema; none exists.
- asset_pack_missing, content_unusable: deferred to cache task 5 (content-fetch), which sends them as declines; on
  main no join is declined for them, so neither log is read for them. What is here is the server's side of any
  decline a client sends: `a_client_that_declines_for_the_server_s_content_has_its_detail_logged_by_the_server`,
  through a test peer.
- The detail's bounds: `protocol.rs#a_decline_whose_detail_is_not_one_line_of_text_is_refused`,
  `#a_detail_is_made_of_any_formatting_within_its_field`; the words: `announcement.rs#each_disagreement_gives_the_client_s_value_and_the_server_s`;
  the log's name for a reason is its `declines.json` field: `declines.rs#a_decline_text_is_named_by_its_field`.
- Local, targeted: `cargo test -p mork-core -p mork-server --lib` (265 and 61 passed), `--test scenarios --
  handshake a_full_table_gives` (11 passed).
- CI: run 48448696175 on 33972f07, linux and windows green (run 48447942473 on be83ce72 failed: rustfmt, a
  101-line `decode`, and the header lacking the detail's size, all fixed in 33972f07). Main moved since the base
  (d389ae8e) only in `.work` records of slice/cache and the project, so the branch merged with main builds the same
  code.
- pi's review (fix first): the detail went to the on-screen log; the tests read the view, not the client's log.
  Both fixed: `visit_log` keeps the detail unshown, and the tests above. CI: run 48452868543 on 97219e12, linux
  and windows green; its log has "ok: full server", "ok: declined join" and "unit-test: 28 checks, 0 failed" (linux
  and asan).
- pi verify after the fixes: Must 1 resolved; Must 2 resolved by the criteria restated to the coverage it found; merged to main in 686f088f, main's changes since the branch's CI were docs only

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-WKXBE4UQWRSC7MZS gains refs to `core/src/protocol.rs#MorkDeclineDetail`,
  `server/src/session.rs#log_decline` and `client/src/visit_log.c#visit_log_declined`; its consequence "Existing reasons gain
  their detail" is done for the declines.
- [x] decision: D-HH3NYQT5LVTDT3SP, D-4AKEMTYWHOHIXSMO and D-4Y4EBIKXBMFBDA77 name the ALPN `mork/handshake2`;
  it is `mork/handshake3` now, as `Declined` carries the detail. D-HH3NYQT5LVTDT3SP's "the client then joins or
  declines with a code" becomes "with a code and its detail".
- [x] backlog: task 5 (content-fetch) sends `AssetPackMissing` and `ContentUnusable` through
  `mork_core_decline_join`, which then needs a detail of the failure: the content calls' `why` holds the client's
  own paths (`capi/src/actors.rs#kind_files`), which the server's log should not get, so the detail it sends is
  made apart from the `why`; and `ContentMismatch` gives the announced and the sent identities as
  `announcement.rs#digests` does.
- [x] backlog: the server's other lines for an operator (its start-up lines and its counters, `server/src/main.rs`)
  are printed by the binary, while the library logs through `ServerOptions::log`; a later failure path an
  operator meets logs through the same function.
- perf: no performance surface on a hot path: a detail is made only when a join is declined, into a fixed
  192-byte field without allocating; `Declined` grows by 192 bytes, once per declined join; the client's view
  grows by 192 bytes; the server's log line is a `println!` on the network runtime, once per declined join. No
  gap.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the detail on the wire and in both logs, every reason; ALPN to mork/handshake3
- 2026-12-10 CI green on both jobs (run 48448696175)
- 2026-12-10 pi: fix first; the detail kept off screen (visit_log), the client's log read per reason
- 2026-12-10 lead: criteria restated to the coverage pi verified (real binaries where producible, composed otherwise) and the two reasons task 5 sends deferred to it; pi verify: no code defect
- 2026-12-10 phase execute → finalize
