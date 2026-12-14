# What predict-walk's tracer taught about the big picture

Slice/predict-walk's tracer (task 1 of U-Z6CGNDOIBQFD2UYB, walk before the echo) merged at 94509a84 and was first played on the demo server at cdd98eaa. The direction review that followed is on the mork shelf (`/_/s/l5mpivd5iq`, `predict-walk/direction-review-predict-walk-t1.md`).

- **A tracer is proven through the shared scenario.** Prediction's two real bugs passed every module test and surfaced only when the production walk ran against a real server and replica. The first was a base exactly at the horizon treated as overtaken; the second was a chunk being replaced by itself read as not current. Hardening therefore starts from the cases that cross peers, and synthetic traces come after.
- **A wait added to make a test pass is a bug report, not a fix.** The readiness wait hid the second bug. Finding its cause removed the wait and made the scenario stricter.
- **The client keeps two poses on purpose.** The shown pose runs ahead; the server's pose stays the authority, so lights, other players' views and every build are judged at the server's pose. Where one path uses the shown pose instead (aim and dig, for now), that is a recorded deviation, and predict-build settles it.
- **Corrections under impairment are mostly quantisation.** About a fifth of compared replays differed by at most 0.1 mm. A correction rate is only meaningful beside its distance histogram and the share that is visible on the wire.

**After the tracer:** predict-walk's hardening (task 2, `d0e41cac`) and predict-build's design have landed, and the owner settled `prediction-latency: rtt-100` (50 ms and 2 % loss each way) and `impaired-play: second-server` (2026-12-13). Task 2 dropped `each-way-100`, so measurement (task 3, `869b72c0`) ran `rtt-100` alone alongside clean, and play runs on the clean `:7777` and impaired `rtt-100` `:7778` demo servers, now at `78aaf23b`.
