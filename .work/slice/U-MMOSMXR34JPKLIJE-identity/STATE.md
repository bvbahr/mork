---
phase: execute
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


## Next
A Fable security review of slice/identity (worktree .claude/worktrees/agent-abc75f9680e157a74) is running; then fixes, merge of main after dig lands, suite, merge. Owner calls to put on a sheet with the shots: where keys and pins live (built: XDG data folder, --identity overrides; server --data), the prompt's text and offers (no accept button for a changed key), the old character on a key change (built: orphaned).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch slice/identity at 4926774 (4 commits): suite 114 s of 120 s on a loaded host, check 9 s; shots trust.png, untrusted.png, changed.png, refused.png under /opt/coding/share/mork/identity/
- Criteria 1-3: core/src/net/trust.rs unit tests, server/tests/identity.rs (returning player stands where they left, takeover counted, full table refuses a stranger and readmits a known player, new server asked once then pinned, refused trust starts no session and pins nothing, changed key keeps the old pin), client-test changed-key scenario, window-ui leave, retry, trust and changed key
- Criterion 4: stays on ring 0.17 under rustls; aws-lc-rs would bring cmake, nasm and OpenSSL-licensed code for post-quantum exchange the game's traffic does not need
- Criterion 5 (rob1, c2ae162, load about 1.1): 8 strangers welcomed within 58 ms and landed within 2.19 s, 8 known players within 36 ms, of 5 s; server block 32.4 MB, a seat 2.86 MB, a kept character 76 bytes; tick p99 825 us; connect-to-playable 2.66 s with the trust click scripted; launch-to-first-frame 4.29 s of 3 s, which predates the slice

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a player is its key's fingerprint, taken from the TLS handshake; the server holds no connection while the player is asked; the newest session of a player wins; character capacity is content
- [ ] decision: the crypto provider stays ring (D-2ALCNHCOIESHETD5 revisited)
- [ ] learning: the UI's Luau sandbox has no string or table library, so formatting a mod needs is done in C
- [ ] learning: scripted clients sharing one identity take each other's sessions over; each needs its own player
- [ ] backlog: what becomes of a character orphaned by a client key change (11b)
- [ ] backlog: a superseded session blocked delivering to a dead connection can delay a takeover until the idle timeout
- [ ] backlog: trust.png is overwritten when the player is asked a second time
- [ ] backlog: (perf) a seat costs 2.86 MB, mostly its lane
- [ ] backlog: (perf) the suite is at 114 s of 120 s on a loaded host; this slice adds about 10 s
- [ ] backlog: (perf) launch-to-first-frame is 4.29 s against 3 s on rob1, from before this slice
- [ ] process: MORK_DEPLOY_ENV is unset on this host, so a frame deploy fails until given MORK_DISPLAY=:0 DRI_PRIME=1
- [ ] perf: join cost measured with and without the question at 8 players, server bytes per seat and character, connect-to-playable on rob1. Not done: one client's handshake alone (lost in LAN noise). Gaps: seat size, suite headroom, first frame

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
