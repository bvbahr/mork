---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The real core generates chunks from the terrain seed (D-FM5HROUS7T3JWQNK, D-BRJGP6EVDI7UABQI) on its workers, writing into client-owned slots per D-AHGQ7ATNXARUGNTS
  - The server streams the seed and edits to each client, with per-chunk hash checks and a refetch after a gap (D-X64KZJS6PXJEYSZI)
  - An edited chunk is stored whole and versioned, as the save will hold it (D-XKHGXTMKAA3T5NQO), and a scripted edit reaches every client
  - 'A headless scenario test: two or more scripted clients agree on every chunk hash after edits, also through the link conditioner under loss, inside the suite''s budget'
  - Streaming bandwidth and server tick time are measured by the scenario against D-CBCY4M2MH23FPM7A, and the session block is sized from a stub announcement until slice 5 lands
---

# slice/world

## Purpose
The server generates one world from the terrain seed and streams it, with edits, to every client, so slice 6 can render and play it

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch e64f084..6b3ccbd (coder report): 3 scripted clients, 48-chunk window, 24 edits in two bursts; every client matches the server's hash on all 48 chunks after each burst, clean and at 10 ms / 20 % loss (12 to 15 refetches repair 29 differing digests); 72 of 72 edits applied clean with 0 refetches. Tick work p99 143 to 290 us release, 2.6 to 6.4 ms debug; steady 57 to 59 kbit/s per connection, bursts up to 1.1 Mbit/s. Sim at 30 Hz. C API version 2. check 5 s, test 19 s of 120. Cold rebuild in its own build folder. Opus review pending; rob1 measurement not yet made.
- Fix round 6091e62, a9e13fe, b7d324f (coder report): one ring writer; bounded per-client wants and subscriptions with visible Refused (protocol v3); fixed generation pool; follow-on edits chained (81 applications, 0 refetches on clean link); non-blocking session end; C API tests for every new call; secret seed out of content. rob1 release via deploy (unstamped, pre-stamp): tick p99 34 us clean / 63 us lossy (8 ms), off-tick world work p99 383 / 639 us, peak 481 / 1021 kbit/s (8000), steady 58 / 57 kbit/s (256). check 3 s, test 18 s. Departures: no per-worker rings or per-slot cancel (D-AHGQ7ATNXARUGNTS). Next: merge main, stamp the world run, re-review.
- Stamped rob1 run through deploy at 32d1448 (clean, release, rob1 i7-6820HQ, load 0.5, others 1.2 cpu-s over 8.9 s): tick p99 136 / 35 us (8 ms), off-tick world work p99 639 / 511 us, peak 458 / 1061 kbit/s (8000), steady 59 / 57 kbit/s (256), 81/81 edits on the clean link, mismatched and failed 0. Runs are short (100-200 ticks), so p99 is the max: honest, not a budget figure. Opus re-review: earlier findings fixed; left: connect releases the session before a fallible call (R1), a stale safety comment (R2), the burst limit unexercised (R3); sent back.
- Merged to main as 0a7afb9 after the final round (3ac10fe connect refuses while a session is not Absent; 6263d0d a 300 kbit/s scenario proves the pacer binds, peak 304-328). Main: check 7 s, test 19 s. Criteria: workers generate into client slots (core worldgen, workers.rs); seed, edits, per-chunk hashes and refetch (protocol v3); edited chunks stored whole and versioned (store.rs), every scripted edit applied on every client; three clients agree on all 48 chunks clean and at 20 % loss in the suite; bandwidth and tick measured against D-CBCY4M2MH23FPM7A in the scenario and stamped on rob1; session block sized from the stub announcement.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-FSLDFU4UE2IYJJPF the secret seed never enters the repo
- [x] decision: D-6QHJOSKYWLWC7E27 refuse an unserved want visibly and keep the client
- [x] backlog: B-A5F2GN3MT54BPDXG per-worker rings, per-slot cancel and un-want (the recorded departure from D-AHGQ7ATNXARUGNTS)
- [x] backlog: B-ZD6EKICRGMLAYAMH regenerating unedited chunks (perf)
- [x] backlog: B-VTWF4XKQMEQLSVV6 a longer rob1 run for real percentiles (perf)
- [x] backlog: heap tables into the blocks, the announcement's caps and the session footprint's inputs are already B-NM7PKKTUHM2WPBKO, B-DELP6VLULURXXGPF and B-T6EVE7P5MPFQKW63
- [x] perf: done: the tick and edits encode once into reused buffers, client reads reuse theirs, per-client wants and subscriptions are bounded, generation runs on a fixed pool, the per-client scan is O(1), answers are paced on wire bytes and a 300 kbit/s scenario proves the pacer binds; stamped rob1 release numbers are far inside budget (tick p99 136 us of 8 ms, steady 59 of 256 kbit/s). Not done: the counting-allocator test (B-JUPNBGEG5QL32I2A), per-answer Vec payloads. Gaps: regeneration per want (B-ZD6EKICRGMLAYAMH), short runs (B-VTWF4XKQMEQLSVV6), heap tables outside the blocks (B-NM7PKKTUHM2WPBKO), the 8 Mbit/s burst unreached by a real window until the view-distance target exists
- [x] process: a subagent resolved a merge with a Python script against the owner's edit-tool rule and said so; briefs already state the rule, so nothing to change

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 Opus review: three high (two writers on the client ring, unbounded server growth, a server-wide subscription cap that disconnects), nine medium, six low. Sent back to the coder with main's build fix to merge; worldgen numbers wait on the owner's sheet; the secret seed leaves committed content.
- 2026-12-04 phase execute → finalize
