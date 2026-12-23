---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you run or judge a measured run of the suite
  - you choose where a timing is taken
refs:
  - scripts/test.sh
  - scripts/suite-measure.sh
  - AGENTS.md
  - PILLARS.md
  - mise.toml
---

# D-P3OJF4OCK3VFPXCE The suite's time is judged on a quiet measuring host, not the build host

## Context
D-RU5OXNOXJ2EKDEIZ put the suite's time on the build host, the host the agents run on. The agents now run on a development machine that several agents and builds keep at load 20 to 45, where a measured run would wait out its quiet-host gate and go void (D-4DCUEZRCVRYPM5K4's 7 %) nearly every time.

## Decision
The suite's measured run is taken on a measuring host apart from the build host: a quieter machine that agents do not develop on, named in the build host's untracked `AGENTS.local.md` (owner, 2026-12-11). The build host builds and runs the unmeasured suite as before, and starts the measured run on the measuring host. The game's budgets stay on the reference machine. This amends where D-4DCUEZRCVRYPM5K4 judges the suite and what D-RU5OXNOXJ2EKDEIZ judges on the build host; their rules for a measured run stand.

## Why
A judgement needs a machine whose load is not the agents' own. On the build host the gate would void almost every run, so the budget would never be judged; on a quiet host it is judged most runs, and the void rule still guards the rest.

## Consequences
- The measuring host needs a checkout and the toolchain, and ssh access from the build host, set up by the owner.
- Its first counted run is the suite's new baseline, and the 120 s budget is reviewed against it (owner, keep-then-review); the review set 151 s, on the powersave governor. The run is taken on performance since 2026-12-23 and gets a limit of its own (D-4DCUEZRCVRYPM5K4).
- Suite times from different hosts are not compared (D-RU5OXNOXJ2EKDEIZ).
