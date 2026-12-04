---
status: accepted
date: 2026-12-04
read_if:
  - you add tests, a test suite or a CI step
  - you add a C source, header, third-party dependency or Rust crate
  - you change the build or its flags
refs:
---

# D-LLHSP6UXEYNJMLBR The development cycle stays lean: the full test suite runs in under 120 seconds, and builds are engineered to stay fast

## Context
mork is built by a person and several coding agents in parallel, all iterating on one development machine (an i7-11700KF desktop, 16 threads). Every build and test run sits inside that loop many times an hour, so its cost compounds.

## Decision
- The full test suite runs in under 120 seconds on the development machine. A change that would break the budget makes tests cheaper or moves them, rather than raising it.
- The C sources are engineered for lean build times, and so are the Rust crates: build time is a design constraint, weighed like frame time.
- Build and test times are measured and visible, so a regression shows when it lands, not months later.

## Why
- Fast feedback is what keeps quality high: a suite that runs in seconds gets run on every change, and a slow one gets skipped.
- Build cost grows with every header and dependency, and cutting it later means restructuring code that already depends on the slow shape; designing for it from the first file is cheap.
- Agents work in parallel worktrees on one machine, so build and test load multiplies by the number of agents.

## Consequences
- Headers stay small and include little; third-party sources are compiled once and cached, never rebuilt with our own code.
- Rust crate boundaries, dependencies and procedural macros are chosen with compile time in mind.
- A test that cannot fit the budget becomes a separate, named suite that runs on purpose, not part of the full suite.
- The spikes report clean and incremental build times, so the decision has numbers to start from.
