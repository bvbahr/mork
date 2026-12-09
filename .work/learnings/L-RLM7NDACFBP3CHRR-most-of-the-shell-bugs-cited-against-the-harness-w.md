---
date: 2026-12-09
read_if:
  - you weigh moving scripts to another language
  - you blame a bug on shell
refs:
  - tools/harness/src/main.rs
  - scripts/lint-shell.sh
---

# L-RLM7NDACFBP3CHRR Most of the shell bugs cited against the harness were not the language's

## Observation
Most of the "shell bugs" cited in task/harness-language's evidence were not the language's: the racy index was git's stat-cache rule, the checkout that moved during a build was build.sh's check doing its job, and the twin helpers were two units editing a file no unit owns. The shell-shaped ones were process ownership, signals, pipelines, file modes and records parsed from text.

## Why it matters
Judge a move to another language by the bugs the language causes, not by every bug found in its files: the same design in Rust keeps the others. The shell-shaped kinds decided the harness's move to Rust and the glue's gates (one shell, the mode gate).
