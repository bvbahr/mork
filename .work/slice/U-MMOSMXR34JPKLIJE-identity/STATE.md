---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - A client keypair identifies the player and the server has a stable key; a client trusts a server on first use and pins it
  - Scenario tests cover a reconnect that restores the character's position, a changed server key and a refused trust
  - The refused trust is driven through the base UI screen, which gains its trust states (first use, changed key, refused), with shots
  - The crypto provider is revisited and the outcome recorded (D-2ALCNHCOIESHETD5)
  - The handshake's added cost to join and the server's per-player memory are measured on rob1 against the budgets
---

# slice/identity

## Purpose
Slice 11a of shared-world's PLAN.md: the same player comes back. A stable server key, a client keypair that identifies the player, servers trusted on first use (D-PGXHPDFUMPM7NPDX), and a character whose position and kit survive a reconnect.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch slice/identity at 4926774 (4 commits): suite 114 s of 120 s on a loaded host, check 9 s; shots trust.png, untrusted.png, changed.png, refused.png under /opt/coding/share/mork/identity/
- Criteria 1-3: core/src/net/trust.rs unit tests, server/tests/identity.rs (returning player stands where they left, takeover counted, full table refuses a stranger and readmits a known player, new server asked once then pinned, refused trust starts no session and pins nothing, changed key keeps the old pin), client-test changed-key scenario, window-ui leave, retry, trust and changed key
- Criterion 4: stays on ring 0.17 under rustls; aws-lc-rs would bring cmake, nasm and OpenSSL-licensed code for post-quantum exchange the game's traffic does not need
- Criterion 5 (rob1, c2ae162, load about 1.1): 8 strangers welcomed within 58 ms and landed within 2.19 s, 8 known players within 36 ms, of 5 s; server block 32.4 MB, a seat 2.86 MB, a kept character 76 bytes; tick p99 825 us; connect-to-playable 2.66 s with the trust click scripted; launch-to-first-frame 4.29 s of 3 s, which predates the slice
- Security review (Fable) at 4926774: authentication and trust on first use hold (probe: a client or server showing a certificate it does not own, and a client with none, are refused); two must-fixes, both reproduced: one stalled session blocks every join, 256 throwaway keys fill the character table in 8.6 s; /opt/coding/share/mork/identity/review-findings.md
- Review fixes, slice/identity at afb177c (12 commits on 4926774): suite 102 s of 120 s at load 4.7 (110 s before), check 6 s; a replaced session is closed from the network side with its own close code and every join waits at most join_patience_ms (5000); a character is kept for good after players.keep_character_after_s (600) of play, so the flood costs about 5.3 hours of all 8 seats instead of 8.6 s; handshake key proofs tested; resumption off; pins and keys safe across processes; one text form of a key; a known-servers screen; shots retaken plus known-servers.png
- rob1 at afb177c (quiet): 8 strangers welcomed 59.5 ms and landed 2.195 s, 8 known 34.5 ms, server block 32.44 MB, seat 2.86 MB, character 96 B, tick p99 in the join test 944 us (825 before, 68 ticks, one run), connect-to-playable 2.63 s; log rob1-world-afb177c.log
- Main (with dig) merged into slice/identity as 19fa120: API 11, protocol 10; suite 100 s of 120 s, check 6 s; rob1 world run 3 passes 19 of 19 (strangers welcomed 155 ms, landed 2.26 s; known 34 ms; 8 players building tick p99 696 us); run 1 failed a_tick_full_of_edits_to_fresh_chunks_holds_the_budget at 8.13 ms of 8 over 40 ticks, a path identity does not touch
- Re-check (Fable) of 4926774..19fa120: merge as is; probe at the tip: stalled first session, second welcomed in 72 ms and a stranger in 15 ms; 300 fresh keys then a new player welcomed in 34 ms; posing client, no certificate and posing server refused; the two key-proof tests fail when the signature check is removed. Merged to main as 780be59, suite on the merged result 100 s of 120 s
- Finalize check (2026-12-08): criteria 1-3 by the tests and shots above; criterion 4 recorded in D-2ALCNHCOIESHETD5 (ring stays); criterion 5 measured on rob1 within the 5 s join budget, seat and character bytes recorded, one client's handshake alone left to B-HJKT3FBRVACT5PKE

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a player is its key's fingerprint, taken from the TLS handshake; the server holds no connection while the player is asked; the newest session of a player wins; character capacity is content (D-PGXHPDFUMPM7NPDX, D-U5OHKI2VEOLJ6MUD)
- [x] decision: the crypto provider stays ring (D-2ALCNHCOIESHETD5 revisited) (D-2ALCNHCOIESHETD5)
- [x] learning: the UI's Luau sandbox has no string or table library, so formatting a mod needs is done in C (L-QWDERIZ4T6W2FRMM)
- [x] learning: scripted clients sharing one identity take each other's sessions over; each needs its own player (D-PGXHPDFUMPM7NPDX, a consequence)
- [x] backlog: what becomes of a character orphaned by a client key change (11b) (B-DE4D5UEPTLYUSUCU)
- [x] backlog: a superseded session blocked delivering to a dead connection can delay a takeover until the idle timeout (fixed: session.rs#until_superseded closes it from the network side, afb177c)
- [x] backlog: trust.png is overwritten when the player is asked a second time (L-G43VZPUGZADF4NJD: both asks show the same screen, nothing to fix)
- [x] backlog: (perf) a seat costs 2.86 MB, mostly its lane (B-FMGTQWKH6ASSAKX3)
- [x] backlog: (perf) the suite is at 114 s of 120 s on a loaded host; this slice adds about 10 s (taken up by task/ci-budget, from B-RNOIDG55YKMDHTQQ)
- [x] backlog: (perf) launch-to-first-frame is 4.29 s against 3 s on rob1, from before this slice (noted on B-PYQWHCN7EXOY4HQR)
- [x] process: MORK_DEPLOY_ENV is unset on this host, so a frame deploy fails until given MORK_DISPLAY=:0 DRI_PRIME=1 (fixed: the host's mise config sets MORK_DEPLOY_ENV)
- [x] perf: join cost measured with and without the question at 8 players, server bytes per seat and character, connect-to-playable on rob1. Not done: one client's handshake alone (lost in LAN noise). Gaps: seat size, suite headroom, first frame (closing commit)
- [x] decision: (pending the owner's sheet) a full character table replaces the least-played unseated character under a content threshold (D-U5OHKI2VEOLJ6MUD, as answered)
- [x] backlog: an operator allowlist as the longer-term bound on who may create a character (noted on B-5WCZVCAMZCNGNNJI)
- [x] backlog: when hostnames arrive the pin keys on what the player typed; single-player on an ephemeral loopback port must not prompt or collide with a stale pin (B-FUVNRQ7F5ZZF3W57)
- [x] backlog: hello_as_version is a trust-everything client in the core's public API, and --ui-clicks ships in the windowed build (noted on B-Z5FCBVQGAJHCDH3T)
- [x] decision: D-PGXHPDFUMPM7NPDX gains the privacy consequence (the player's key is shown to every server, before the pin is judged) and D-2ALCNHCOIESHETD5 the provider outcome (stay on ring) (D-PGXHPDFUMPM7NPDX, D-2ALCNHCOIESHETD5)
- [x] learning: the test core is never dropped, so anything heap-owned on the C API side is released in shutdown by hand; the ASan run catches it (L-HEC3V66A7WC7ADC4)
- [x] learning: merging scenario test binaries roughly halves their time (L-N4C5LEJ6XSARLJVV)
- [x] backlog: --ui-clicks ships in client-window; compiling it out needs a separate test build of the windowed client; hello_as_version can go behind the test-peers feature (noted on B-Z5FCBVQGAJHCDH3T)
- [x] backlog: something leaves mork-assets-hit-* folders in the temp folder (B-OIULOP34DF5BCNLK)
- [x] backlog: looking up a seated character is a linear scan repeated every tick while a takeover waits (B-XRNK5LCMMLDOPWP2)
- [x] backlog: (perf) a_tick_full_of_edits_to_fresh_chunks_holds_the_budget sits near its 8 ms limit on rob1 (2.5-8.1 ms over 40 ticks) (B-5MJ655G37MPYXPNP)
- [x] backlog: (perf) 8 strangers' welcome on rob1 went from 60 ms to 121-155 ms after merging dig; cause not found (B-RIFZUOGBWTC4BHGA)
- [x] backlog: (fixed by identity-followups, abf864f) a join can outwait join_patience_ms when its gate is being answered as the patience runs out (session.rs:95, gate.rs:93-97); loop in seat_asked and correct withdraw's comment
- [x] backlog: (fixed by identity-followups, 96802c1 and 40d32ec) the loose-permissions advice never reaches the player: KeyError collapses into NoIdentity (capi/src/state.rs:525, launch.c:220)
- [x] backlog: (fixed by identity-followups, bc1a0de) key creation fails on filesystems without Unix modes or hard links (trust.rs:197, :252); make the key under the pins lock and say when a folder cannot keep a key private
- [x] backlog: (fixed by identity-followups, e3bf7af) Windows users with a non-ASCII name cannot start: getenv(APPDATA) is not UTF-8 (platform.c:98)
- [x] backlog: a replaced session's screen shows the generic connection-ended text; only the log says why (B-A2YWMX5VSPGOS5YM)
- [x] backlog: 11b must add the live session's ticks when it flushes a character's play time (B-3MWPGZSHA3KFFB6N)
- [x] perf: join, landing, memory and connect-to-playable unchanged on a quiet rob1; a character costs 96 B; not done: one client's handshake alone; gaps: seat size 2.86 MB, strangers' welcome 60 to 155 ms after dig, launch-to-first-frame 4.3 s of 3 from before (closing commit)
- [x] decision: (owner, sheet 2026-12-07-identity-content) the full-table replacement rule stands; slice 11b adds a way out of a table full of kept characters (D-U5OHKI2VEOLJ6MUD)
- [x] backlog: slice 11b releases kept characters from a full table (longest-idle kept character goes, or an operator drop), so honest use cannot lock a server (owner, sheet 2026-12-07-identity-content) (B-DE4D5UEPTLYUSUCU)
- [x] decision: (owner) the player's key and known_servers stay in the data folder (D-PGXHPDFUMPM7NPDX)
- [x] decision: (owner) a changed server key is still refused; the known-servers screen gains a deliberate 'forget this server', after which the player is asked afresh; goes into the identity follow-up task (D-PGXHPDFUMPM7NPDX)
- [x] decision: (owner) no recovery of a lost key's character: D-PGXHPDFUMPM7NPDX stands (D-PGXHPDFUMPM7NPDX)
- [x] decision: (owner) one key for all servers; D-PGXHPDFUMPM7NPDX records the correlation consequence (D-PGXHPDFUMPM7NPDX)
- [x] decision: (owner) the newest session of a player takes over (D-PGXHPDFUMPM7NPDX)
- [x] decision: (owner, follow-up sheet) character capacity stays 256 for LAN play, revisited with 11b; a character's lookup index waits with it (D-U5OHKI2VEOLJ6MUD)

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-07 owner answered 2026-12-07-identity-content: full table as built with a way out in 11b (asked why capacity is not larger), data folder, forget-this-server on the known-servers screen, no recovery, one key, newest wins
- 2026-12-07 drive: the follow-up work runs as task/identity-followups U-FPWSKKQDE6TOIL5N; after it, record the decisions and finalize
- 2026-12-08 task/identity-followups U-FPWSKKQDE6TOIL5N closed: its fixes merged as ac4a77b, harvest at 4065e07
- 2026-12-08 phase execute → finalize
