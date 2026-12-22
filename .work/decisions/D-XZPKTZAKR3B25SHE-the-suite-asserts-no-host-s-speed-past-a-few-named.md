---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you add a test, or a test asserts a time
  - you judge a performance figure or a regression
  - you add a phase to a shared scenario, or a server test
refs:
  - test-support/src/wall.rs#HANG_GUARD
  - test-support/src/wall.rs#Wall
  - test-support/src/wall.rs#Kbit
  - core/src/net/client.rs#load_fetched
  - server/tests/servers.txt
  - scripts/suite-times.sh
  - server/tests/support/world.rs
  - .config/test-targets.txt
  - scripts/scenarios.sh
  - tools/harness/src/scenarios/mod.rs
  - tools/harness/src/scenarios/store.rs#headroom
  - scripts/check.sh
  - tools/harness/trials.json
  - .config/nextest.toml
  - .github/workflows/ci.yml
  - AGENTS.md
---

# D-XZPKTZAKR3B25SHE The suite asserts no host's speed, past a few named margins; performance is judged in shared scenarios on the reference machine; a feature extends a scenario before it adds a test

## Context
The suite did three jobs: the correctness gate, a performance gate through wall-clock bounds, and each unit's proof by a new test. The bounds failed on the shared build host (3 to 7 failures a suite at load 11 to 34) and on CI (the join among seven, three aborts in five runs; a heap total read at a moment), while a pass proved nothing about the reference machine (D-RU5OXNOXJ2EKDEIZ). A test per unit grew test code by 19 k lines in ten days (owner, 2026-12-10). Designed, reviewed twice and checked in slice/test-shape (U-ZNOMEY6DKQTPHO2G); accepted by the owner on drive-calls/2026-12-10-test-shape, "as long as we're pre-pre-alpha". The slice delivered it in steps; `.config/wall-windows.txt` lists the wall windows the suite still holds, and lists none.

## Decision
- The suite asserts counts read after an event the code emits, outcomes in simulated time, and lower bounds on timers the code owns, which load only makes safer. Other wall readings are hang guards or printed figures.
- A few kept checks are empirical margins, not host-independent, and are named as such: thread CPU against coarse limits, the same in any build, at max(today, 3 x the worst debug statistic recorded), the pushed-back client's input margin, and the proxy that may flake, the build accounting's denial set. One that flakes moves to a measured figure; it gains no slack. The walk's stalls flaked on the reference machine and are a measured figure, `walk.steps_stalled`, reported and compared, not judged, as where each walker is at a tick follows the host's timing (D-7ZSMOGYIDFXYGOEJ).
- Performance is judged on the reference machine in measured scenarios, recorded with their stamp (D-RD4M4XKIL3AKTVZI) in the dert shelf's git repo, one immutable entry per run, and compared with a rolling baseline and a pinned anchor. `world` shares its setup with the suite's `world::*` tests; `frame`'s correctness checks stay separate code.
- A valid run over budget is recorded failed at once and confirmed by a second valid run before a backlog item and a bisect; a relative regression is flagged, repeated on the same commit against the same references, and filed if it holds. Void runs confirm and clear nothing.
- The measured run goes once a day on main's head, skipped when nothing is owed and only records or docs changed, plus on demand, at most four scenario runs a day.
- A feature extends a shared scenario before it adds a test; a test that starts a server says why no scenario holds it. The shared tests hold a pinned time target, changed only in review with its reason, and a phase that would pass it goes into a sibling on the same setup. CI holds no aggregate time: the suite's whole time is judged on the measuring host's counted runs against its budget (D-4DCUEZRCVRYPM5K4), while CI still gates each pinned target.

## Why
A bound that measures the scheduler fails on load the test does not own and teaches reruns (L-2F3F3OPZ7SQ2PKS6). One setup in two modes makes extending the measured path cheaper than writing a test, so the easy thing is the right thing. A rolling baseline with an anchor catches what a budget's headroom and creep both hide; a pinned target, not a rolling one, keeps a test's time from drifting up merge by merge (PILLARS.md, Zero drift). Confirming before filing keeps one noisy reading on a shared machine from bringing the reruns back.

## Consequences
- Most budget breaches show after the merge, in the daily run on main.
- The network runtime's heap growth is measured evidence, compared run to run, not a merge-time assertion, because no event orders quinn's frees; a free the code orders is asserted on the thread that does it.
- The suite holds no release-only limit: the budgets its release limits held are the measured run's to judge.
- The stream-rate ceilings are `world` figures; the suite keeps a timing smoke check of the pacer with a derived lower bound.
- A limit is not a fixed truth: whether a budget itself should move needs its own evidence (owner, 2026-12-10), each budget's worst share over the last settled runs (tools/harness/src/scenarios/store.rs#headroom); a breach never moves it.
- The trials stay slice/limits' own. How to add a test is AGENTS.md's.
- Amends D-4DCUEZRCVRYPM5K4, D-CBCY4M2MH23FPM7A, D-RST3TMLDWCF77PJZ, D-N7G7P7MV55V2NHX2 and D-NQZOY45L24TQMRQ7. Supersedes nothing; touches no cornerstone. Revisited when mork leaves pre-pre-alpha (the owner's condition).
