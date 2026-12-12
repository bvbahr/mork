---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you add a tool or a script that runs cargo
  - you change the release build's flags or environment
refs:
  - scripts/build.sh
  - scripts/test.sh
---

# D-RUITRHNFD63Y27BG Tools build in the dev profile; build.sh is the one release cargo caller

## Context
The suite's preparation compiled the Rust crates in release twice: once for the shipped binaries and once for tools run with `cargo run --release`, each with its own environment, so cargo judged one set stale against the other and rebuilt (suite-lead-time, O1).

## Decision
The tools (content, assets, fixtures and the like) build and run in the dev profile. build.sh is the only caller of cargo in release, and the one place its release environment is set, so every shipped binary comes from it.

## Why
A second release caller with a different environment silently doubles the release compile, the largest single cost of the suite's lead time. One release caller keeps the shipped build's flags in one place, so what CI tests and what a deploy ships cannot drift apart. The tools' speed in the dev profile does not show in the suite's time.

## Consequences
A new tool runs through `cargo run -p` without `--release`. A script that needs a shipped binary calls build.sh rather than cargo. This refines D-SD7M4DRPYS7VCG7N (the stamp is applied by the one release caller) and D-25NNWIRHCCKJBMSL (build.sh drives the build).
