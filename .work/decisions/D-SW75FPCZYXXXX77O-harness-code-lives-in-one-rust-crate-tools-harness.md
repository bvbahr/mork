---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you write a script that supervises processes, parses structured data or judges a result
  - you choose between shell and Rust for a test or measurement script
  - you add a subcommand or a dependency to tools/harness
refs:
  - tools/harness/src/main.rs
  - scripts/env.sh#harness
  - scripts/test.sh
  - scripts/build.sh
  - scripts/bundle.sh
---

# D-SW75FPCZYXXXX77O Harness code lives in one Rust crate, tools/harness; glue that runs tools in a line stays shell

## Context
About 2.9k lines of shell had grown into a test harness: the stamp, the measurement lock, the quiet-host wait, the verdicts, the server and window scenarios and bundle-run's process tree. Shell fits linear glue that runs a tool and stops at the first failure; it fits badly the three jobs the harness grew into: supervising processes (one trap per signal, no ownership), reading structured data as text, and judging a result that only an end-to-end run tests (task/harness-language).

## Decision
- The owner's call (sheet 2026-12-09-harness, move=harness-only): code that supervises processes, parses structured data or judges a result is harness code and lives in one Rust crate, tools/harness (mork-harness).
- The crate depends on nothing in the workspace; external crates come only from what Cargo.lock already holds, with the features the workspace already builds them with.
- In a checkout it is a dev tool, reached through env.sh's `harness`, the one way every script reaches it: the suite runs the binary it built, which test.sh names in `MORK_HARNESS`, and any other caller, a deploy from a checkout among them, runs it through `cargo run -p`; in a bundle it is a release binary that build.sh builds for the bundle and bundle.sh ships (D-RUITRHNFD63Y27BG).
- Glue that runs tools in a line and stops at the first failure stays shell, under the scripts' one shell and mode gate.
- It moves in steps, each replacing its layer and deleting its shell in the same merge: the measurement law first (task/harness-language step 1), then the process layer with every script that uses it, then bundle-run.

## Why
Process ownership, signals, pipelines and text-parsed records are where the harness's shell bugs came from, and they are the language's; the glue has none of them, and its two traps (a failing pipeline head, a file's mode) want a rule and a gate, not a new language. A crate with no workspace dependency builds in seconds and is never rebuilt by an edit to the core, which keeps build cost, a design constraint (D-4DCUEZRCVRYPM5K4), small. The stamp names the build that build.sh then compiles, so in a checkout the harness cannot come from build.sh: it is a dev-profile tool that cargo builds there, and a shipped binary only where no workspace exists. The suite runs its built binary as it is, since cargo's look at whether it is current costs each of the suite's many calls more than most calls take.

## Consequences
A new script that supervises, parses or judges is a subcommand of the harness, not shell. The harness's build has a stated ceiling (dev cold 10 s, warm 2 s, release cold 15 s), set from step 1's measurement on the reference machine. Steps 2 and 3 are backlog, each its own unit; until they land, the process layer, the scenarios and bundle-run stay shell. The check's and analysis's runners stay thin shell steps; they move into the harness if the check needs scheduling again, or a pass cache is wanted (task/check-speed).
