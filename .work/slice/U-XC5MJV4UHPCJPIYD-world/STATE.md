---
phase: execute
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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
- 2026-12-04 Opus review: three high (two writers on the client ring, unbounded server growth, a server-wide subscription cap that disconnects), nine medium, six low. Sent back to the coder with main's build fix to merge; worldgen numbers wait on the owner's sheet; the secret seed leaves committed content.
