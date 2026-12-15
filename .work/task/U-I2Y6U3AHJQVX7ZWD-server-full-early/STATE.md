---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'Tests written first and seen to fail on main: at a server whose every seat another player holds, a joining stranger is declined as full ("every seat is taken: capacity.players is N") in answer to its hello, so it is announced nothing and fetches no content: the view shows no announcement and the server''s content-sent count does not move'
  - At a full server, a player whose link died still takes their session over (sessions_replaced 1, sessions_ended_lost 0), and a join straight after an orderly leave is admitted, both shown in the reworked full-server scenario
  - Connection places stay capacity.players + capacity.joins_in_flight, and the transport still refuses past them with its own detail, tested
  - The protocol digest moves, through protocol.rs's account of the hello's decline, with no layout or ALPN change; the C client's full-server run logs the decline with no server announcement
  - check, analysis and timeout 10m mise run test pass on the branch tip, and CI's linux, windows and windows-run jobs pass
  - D-YQ7DUUPOZY6J7B5R is superseded by a decision that says where a full server declines a stranger
---

# task/server-full-early

## Purpose
Tell a stranger that a full server is full in answer to its hello, before the announcement and the content stage. The stranger then costs no content bandwidth and does not wait, and a player whose link died can still take their session over.

## Scope
In:
- Each seat's lane records its session's player, beside the ticker, under the lane's mutex: `Lane::attach(ticker, player)` sets it and `Lane::leave` clears it. `Lane::held_by_another(player)` reads it.
- After the protocol check, the server's join declines `ServerFull` with the seats' detail when every seat is held by another player's attached session. One function builds the detail for this decline and the seat check's.
- The wire: protocol.rs's module doc says, in the join's run and at `:15-16`, that a full server may answer the `Hello` with `Declined`. The digest moves because the session's meaning changed, and the layout does not change. Update the comments in core's client and server that describe where a full server declines.
- Tests: module tests of the lane's holder and of the verdict. The full-server handshake scenario is reworked and renamed, with an explicit `Silent::leave` in the test peers. The cache scenario gets an extra phase and a new name. The C-client full-server run asserts that no announcement was shown. `servers.txt` follows the renames.
- At finalize, D-YQ7DUUPOZY6J7B5R is superseded (draft text in DESIGN.md).

Out:
- Telling a new player early that the character table or the actor table is full (`Full::Characters`, `Full::Actors`, `Full::Walled`). Only the sim can judge these, and the seat check still answers them (owner item 2; no backlog item).
- Any change to the sim or the gate.
- A join that is behind another join for the last vacant seat. It still fetches and is declined at the seat check, as today.
- Any change to the client's code or its text. The client already shows a `Declined` that answers its hello.

## Context & constraints
- The client proves its key in the TLS handshake, so the server knows who is joining at `Pending::establish`, before the hello. A connection that is refused before authentication conveys nothing (D-YQ7DUUPOZY6J7B5R). That is why the spare connection places exist, and why the early verdict comes after the handshake.
- A dead link's session holds its seat until the takeover supersedes it, so a returning player's key is the key the seat is held by. This is how the server tells a returning player from a stranger before content.
- These must stay true: the takeover (D-PGXHPDFUMPM7NPDX), a rejoin straight after an orderly end is admitted (D-76SZGSFVJWX72H5A), a decline names the true reason (D-WKXBE4UQWRSC7MZS), the protocol is judged first (D-HH3NYQT5LVTDT3SP), the patience runs from arrival (D-KYR4DJWGXA6T6D4N), and static allocation (cornerstone D-PSG42SGCEEZ762OS: the holder is a fixed field of each lane, which `players` sizes).
- The early verdict may let a join through that the seat check will then decline. It must never say full when the seat check would admit or take over. The seat check remains the authority.
- Adding a test: module tests first. The server-level proof reworks two existing scenarios and starts no new server.
- Records other than this unit's are edited on main by the lead (AGENTS.md).

### Origin
Promoted from backlog: B-FAF4YASKH62RQNCG Tell a joining client the server is full before its content stage

### Why
Since D-YQ7DUUPOZY6J7B5R, a full server admits up to `capacity.joins_in_flight` connections past the seats, so that a player whose link died can take their session over. A stranger among those connections is handshaken and announced, and may fetch the whole content payload before the seat check declines it as full. Telling it the server is full earlier, at the announcement or before the content stage, would save that bandwidth and the stranger's wait. The cost is bounded today (at most `joins_in_flight` at a time, each within the join patience), so this is a saving, not a fix.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- owner (review57 sheet, 2026-12-15): next.

### Owner items (non-blocking: decided defaults, agreed by design review 1)
- A worldgen-skewed client at a full server is told "full" first, and learns of the skew on a later join that finds a seat.
- The early verdict covers seats only. A newcomer at a full character table still fetches before it is declined. This is noted in the decision's consequences, and no backlog item is filed.
- The server-full log line does not name the stage. It is one line, the same at the hello and at the seat check.


## Next
- The owner items above go on the owner's sheet as decided defaults. They do not block the work.
- Execute: follow DESIGN.md's steps 1-5 in order, with the failing tests first (the scenario phases and the C-client assert, seen to fail on main).
- Harvest at execute: a `perf:` line (bandwidth saved per stranger, the early check's O(players) atomic reads per join, no measured run needed), and the decision draft from DESIGN.md.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Failed first, on the unchanged server code (tests and the core's `Silent::leave` only):
- handshake scenario (`..._declines_a_stranger_at_its_hello_...`): panicked at the announcement assert, "declined before it was announced to", the view holding the server's announcement.
- cache scenario (`..._a_stranger_at_a_full_server_fetches_nothing`): "a stranger at a full server fetches nothing", left 4, right 3.
- C client run (`harness run client-test linux`): "FAIL: the full server announced itself to the client, not declining at the hello", its log holding the "server: build" line.
- The two module tests of lane.rs have no failing run: they call `held_by_another` and `every_seat_held_by_another`, which did not exist, so they did not compile.

On the tip, after the code:
- The four tests above pass (module tests, both scenarios). Phase 2 (takeover: sessions_replaced 1, sessions_ended_lost 0), phase 4 (transport refusal past the places, its detail and log line, `Silent::leave` then a free place) and phase 5 (a join straight after an orderly leave is `Connected`) pass in the reworked handshake scenario.
- `mise run check`: passed, 17 s of its 60 s budget. `mise run analysis`: passed, 9 s of 60 s.
- `timeout 10m mise run test`: passed, 1300 Rust tests, the suite 112 s of its 151 s budget (unmeasured build host; time not judged). The C client's full-server run passes with the new assert.
- The protocol digest moved through protocol.rs's doc (no layout, no ALPN change); the tests that pin the layout pass unchanged.
- `dp check` is expected to warn that D-YQ7DUUPOZY6J7B5R's ref names the renamed handshake scenario: the lead's supersede at finalize replaces that record.
- Squash-merged on main after code review 1 (merge, no Must; fixes in ad844406). Merged result: check and analysis pass; suite 96 s of 151 (a first run failed one content-cache test, a load race unrelated to this change, filed B-R3UXH4M4RXVDEJUH). Branch CI 49646460239 green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: bandwidth saved per stranger at a full server is the whole shared payload (the cache scenario: content sent stays 3 instead of 4) and its content-stage wait; the early check costs one uncontended mutex lock per seat per join (at most `MAX_PLAYERS`) and nothing in the sim; not done: the full character table and actor table still fetch before the decline (out of scope, noted in the decision); no gap left, no measured run owed
- [ ] process: a test module was appended with a shell heredoc against the editing rule
- [ ] decision: supersede D-YQ7DUUPOZY6J7B5R with "Connection places are the seats and the joins in flight; a full server declines a stranger at its hello" (text in DESIGN.md, written on main by the lead)

## Log
- 2026-12-15 initialized
- 2026-12-15 designed: the decline at the hello, judged from each seat's published holder
- 2026-12-15 design review 1 (revise lightly): each seat's holder now comes from the session's own attach and leave; the rejoin and digest reasoning corrected; Silent gets an explicit leave; owner defaults agreed; phase execute
- 2026-12-15 phase initialize → execute
- 2026-12-15 executed: tests first and seen to fail, then the holder on each lane and the decline at the hello; check, analysis and the suite pass
