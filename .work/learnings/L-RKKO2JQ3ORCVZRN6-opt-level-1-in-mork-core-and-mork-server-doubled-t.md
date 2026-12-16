---
date: 2026-12-16
read_if:
  - you consider lowering mork-core's or mork-server's dev opt-level
refs:
  - Cargo.toml
  - server/tests/night.rs
---

# L-RKKO2JQ3ORCVZRN6 opt-level 1 in mork-core and mork-server doubled the Rust tests' time and aborted night's join-before-night in a measured run

## Observation
One measured suite on the measuring host, 2026-12-16: at opt-level 1 the Rust tests took 630 test-seconds against
331 at opt-level 2; `world viewer` and `world crowd` went over their pinned targets, and night's
`every_client_sees_the_glowstick_wielded_and_night_hunt` aborted as the client had not joined before night. The
commit is kept on branch `exp/build-speed-opt1`. The same change halved the cold build on the build host.

## Why it matters
The build time opt-level 1 saves is spent twice over by every suite run, and the timing D-RST3TMLDWCF77PJZ guards
shows at once. A single run, so a later attempt repeats it before reading much into the abort; stops being true if
the tests stop leaning on the core's and server's speed.
