# Plan

Resolve DESIGN's owner gates and update criteria before execute. Each step carries its own tests and evidence; later proof is not permission to ship a weaker tracer.

## Steps

- [ ] **1. Playable tracer — build, stop, restart, rejoin.** Wire the single production save path through the data folder, validated startup, block, sim boundary, periodic worker and final stop. Include identities, seeds, clock, whole edited chunks, sky rebuild, live character projection and kit, plus the approved mob policy. Keep test and trial data isolated per world; do not let an earlier run seed a later one. Extend the existing kit/rejoin setup with a real edit and restart.

  Done when: after a clean stop and fresh start on the same folder the same key sees the edited block and version and resumes at its changed position and facing with its kit and chosen hand; a different key starts fresh. A module round trip uses a valid non-spawn kit. The path has bounded allocation, atomic publication, timely flush and refusal checks from the first playable commit. Hand off for demo, manual and direction review; this is not slice closure.

- [ ] **2. Prove restoration and refusal at startup.** Branch from the tracer's saved fixture. Change each identity independently with otherwise valid bytes, then change only a tunable. Exercise changed creation defaults, empty running time, stopped time, a roof across chunk boundaries, a subsequent edit and another restart. Cover the approved mob outcome.

  Done when: all three failures start no listener, give the right plain remedy and log both values without exposing a secret, and preserve the original bytes. Tuning loads; both seeds, regenerated terrain, light, advancing versions and the clock agree. Module tests reject bad lengths, checksum, duplicate rows, invalid fields, insufficient capacities and concurrent writers without replacement.

- [ ] **3. Prove the crash boundary from outside.** In an isolated child running the actual save path, establish cut A by periodic publication. Change both terrain and a still-seated character for B. A test-only rendezvous signals and holds after a partial draft write, before replacement; the parent kills and reaps, then restarts on that folder. Repeat after publication, before clean stop. Use bounded waits, not a race against file size (L-MVCDRJGC2CP2SOMY, L-346HFI27F5JX4TKF).

  Done when: restart sees exactly A then exactly B, including live ticks and hand, never mixed. Controlled scheduler and writer tests cover period extremes, skipped periods, edits during write, late acknowledgement, stalled and failed I/O and stop while busy. No accepted play is over a minute ahead of the durable cut; final success requires the last cut. The parent observes the approved failure outcome.

- [ ] **4. Character-table pressure.** Add the fixed lookup index and approved escape. Exercise repeated flush, leave, takeover, threshold crossing, replacement, reload and release at capacity.

  Done when: totals match elapsed play exactly once at fixed rate and survive a rate change in equivalent time. At `MAX_CHARACTERS` lookup agrees with a linear oracle after mutations and reload, with logarithmic comparison counts on waiting probes. Only the intended row is released; a new key gets a clean kit and play count, surviving keys retain theirs through restart. Under the operator option, wrong key and live-world lock refuse without a write.

- [ ] **5. Verify the whole slice.** Extend block-size and counting-allocator coverage through repeated saves, including writer reuse and index churn. Exercise a fully dirty capture in the shared world workload. Record block growth, snapshot bytes, capture CPU, writer duration, durable age, tick and wait counters.

  Done when: measured allocations match declared capacities, steady paths allocate nothing, the reference-machine `scenario-world` run actually captures and meets standing budgets, and each criterion has linked evidence or an explicit unresolved gap. Account for performance in Harvest before close.

## Verification

Use module tests first, then existing `server/tests` shared scenarios. Register any unavoidable new server/client start in `servers.txt` with its reason (the crash parent must outlive the killed process); no new test binary by default. Keep crash controls out of the shipping interface. Use events and simulated time for assertions; wall bounds only for hang guards. Run `timeout 10m mise run test`, inspect CI Linux, Windows and Windows-run and suite-time deltas, and use the standing measured deploy procedure for budgets. Link logs via dert in STATE.
