---
created: 2026-12-09
priority: '2'
---

# B-377I6JPRMEFYQSYU Run the judged suite on the reference machine from shipped test binaries (nextest archive)

## Why
The judged suite's time (D-4DCUEZRCVRYPM5K4) cannot be measured on rob1 at its load, and the bundle carries no Rust tests. The owner (2026-12-09, reference-machine sheet): "can't we deploy the built binaries and run them straight up?"

## Notes
- `cargo nextest archive` packs the test binaries with what they need; `cargo nextest run --archive-file` runs them elsewhere with no toolchain. Ship it with the release, asan and window binaries, Luau's analyzer and the source tree the tests read, through deploy, and teach test.sh to run from it.
- Keeps D-ZPKOLVF6FK4D3ZIK's "the target keeps nothing": nothing is built there.
- Then D-4DCUEZRCVRYPM5K4's suite time moves to the reference machine: supersede the part of D-I3IQ65MTM54VNXKW that keeps it on the build host.
- After harness-language step 1 if the runner moves into the harness crate.
- Asked 2026-12-10 on drive-calls/2026-12-10-budgets-after-move.ask.json (suite-on-reference): whether it survives D-RU5OXNOXJ2EKDEIZ.
