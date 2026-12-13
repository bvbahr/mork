# What predict-walk's tracer taught about the big picture

Slice/predict-walk's tracer (task 1 of U-Z6CGNDOIBQFD2UYB, walk before the echo) merged at 94509a84 and is on the demo server at cdd98eaa. The direction review that followed is in the session scratchpad as `direction-review-predict-walk-t1.md`; its verdict and changes are on the slice and in this milestone's Log.

- **A tracer is proven through the shared scenario.** Prediction's two real bugs passed every module test and surfaced only when the production walk ran against a real server and replica. The first was a base exactly at the horizon treated as overtaken; the second was a chunk being replaced by itself read as not current. Hardening therefore starts from the cases that cross peers, and synthetic traces come after.
- **A wait added to make a test pass is a bug report, not a fix.** The readiness wait hid the second bug. Finding its cause removed the wait and made the scenario stricter.
- **The client keeps two poses on purpose.** The shown pose runs ahead; the server's pose stays the authority, so lights, other players' views and every build are judged at the server's pose. Where one path uses the shown pose instead (aim and dig, for now), that is a recorded deviation, and predict-build settles it.
- **Corrections under impairment are mostly quantisation.** About a fifth of compared replays differed by at most 0.1 mm. A correction rate is only meaningful beside its distance histogram and the share that is visible on the wire.

**After the tracer:** predict-walk's hardening (task 2) and predict-build's design proceed side by side. Measurement (task 3) runs both latency presets, so the owner's `prediction-latency` answer picks the acceptance preset without blocking the work.
