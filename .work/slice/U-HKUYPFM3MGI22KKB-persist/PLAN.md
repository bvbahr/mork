# Plan

The independent storage tracer is complete. The two open decisions in STATE gate only the work named below. Each task proves its own path; a later fault matrix is not permission to hand off a weaker playable tracer.

## Steps

- [x] **1. Storage tracer — edit, publish, reopen (neither answer).** Exercise the production storage boundary directly, without enabling partial saves in a serving server. Leave final image sizing, format pin, characters, mobs, scheduling and failure response to integration.

  - Lock an isolated data folder. Prove a second opener loses even across replacement, release permits reopen, and stale drafts and read errors cannot replace a commit.
  - Build the bounded codec prefix, identity checks, checksum and atomic publisher. Round-trip a minimal fixture; vary format, worldgen and structural identity separately and prove distinct refusals with remedy, saved/expected values and unchanged bytes. Tuning alone passes. Reject truncation, checksum damage and excess counts.
  - Capture dirty store slots and reopen on the saved seed. Compare positions, blocks, versions and rebuilt hashes, including edits back to seed and edits while the image is away. Exercise `MAX-2 → MAX-1 → MAX`, reload at each cut, then prove no-op and mutation refusal without side effects. Check slot storage and scratch against declared bounds.
  - With the real publisher in a child, hold by event after a partial draft, kill and reap, reopen under lock; repeat just after replacement. Change multiple chunks between cuts. No sleeps or file-size races.

  Done when: a real edit survives reopen, all checks above pass and the crash pair returns exactly the old then the new image, never mixed. No alternate codec, temporary gameplay mode or demo handoff.

- [ ] **2. Playable tracer — build, stop, restart, rejoin (both answers).** Record rulings and update criteria before gated work. Mob choice gates the section, block sizing, creation/restore path and final format pin; storage choice gates worker error handling. Wire the storage path through validated startup before listening, both seeds, clock, sky rebuild, live character projection with exact duration and kit, periodic worker and final stop. Isolate test and trial worlds. Extend the kit/rejoin scenario with a real edit and restart. Test a valid non-spawn kit in-module.

  Done when: a clean restart returns edited blocks and version, changed position, yaw, kit and hand to the same key; another key starts fresh. Prove the chosen mob behaviour: move a content mob, remove another and create one at the desk; repeat with zero survivors. Persistence returns exactly the saved population and movement states, no duplicate or resurrected spawn; respawn returns exactly the content population once, not the desk additions. Exercise the three identity refusals before listening. Check frozen storage and allocation on the playable path.

  **Before demo:** run the child crash pair on real periodic cuts with terrain and a still-seated character changing together (including play and hand). Under controlled time prove refusal at equality and after a late wake with a low tick number, terminal overrun, no extension by pending I/O or late acknowledgement, the chosen write-error response and bounded unsuccessful process exit with a blocked writer, including on stop. Require final publication for clean success. Only then hand off for demo, manual and direction review; this is not slice closure.

- [ ] **3. Extend restoration and fault proof (after 2; mob cases depend on continuity, error matrix on storage policy).** Vary creation defaults, empty running time, stopped time, a roof across chunk boundaries, a subsequent edit and another restart. Exercise malformed sections, duplicate rows, invalid fields, insufficient capacities and the selected mob branch. Cover period extremes, skipped periods, busy coalescing, edits during write, failures before and after replacement, retry limits if applicable, and stop during each writer phase.

  Done when: tuning loads; seeds, regenerated terrain, light, advancing versions and clock agree. Bad saves stay intact. No admitted play exceeds the minute from the confirmed cut; errors never claim a newer cut or a successful final stop without confirmation. Restart always sees one complete publication.

- [ ] **4. Character-table pressure (neither policy directly; offline rewrite uses 2's complete image).** Keep LAN capacity 256 and refusal when no row is replaceable. Add the fixed lookup index and offline operator list/removal by full fingerprint. Exercise repeated flush, leave, takeover, replacement, reload and release at capacity.

  Done when: play counts exactly once; repeatedly round-trip 29 ticks at 30 Hz through 20 Hz and back without loss, add mixed-rate play and check replacement order, ties and just below/at/above threshold. At `MAX_CHARACTERS` lookup agrees with a linear oracle after mutations and reload, with logarithmic comparison counts on waiting probes. A full kept table declines a stranger until removal. Wrong or partial fingerprint and live-world lock refuse without a write. Only the intended row disappears; a newcomer gets a clean kit and play count, surviving keys retain theirs through restart.

- [ ] **5. Verify the whole slice (after integration of both choices and task 4).** Extend block-size and counting-allocator coverage through repeated saves, including writer reuse and index churn. Exercise a fully dirty capture in the shared world workload. Record block growth, snapshot bytes, capture CPU, writer duration, durable age, tick and wait counters.

  Done when: measured allocations match declared capacities, steady paths allocate nothing, the reference-machine `scenario-world` run actually captures and meets standing budgets, and each criterion has linked evidence. Account for performance in Harvest before close.

## Verification

Use module tests first, then existing `server/tests` shared scenarios. Register any unavoidable new server/client start in `servers.txt` with its reason (the crash parent must outlive the killed process); no new test binary by default. Keep crash controls out of the shipping interface. Use events and simulated time for assertions; wall bounds only for hang guards (L-MVCDRJGC2CP2SOMY, L-346HFI27F5JX4TKF). Run `timeout 10m mise run test`, inspect CI Linux, Windows and Windows-run and suite-time deltas, and use the standing measured deploy procedure for budgets. Link logs via dert in STATE.
