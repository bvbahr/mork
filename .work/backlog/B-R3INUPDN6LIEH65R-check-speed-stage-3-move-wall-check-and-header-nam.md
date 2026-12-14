---
created: 2026-12-14
---

# B-R3INUPDN6LIEH65R Check-speed stage 3: move wall-check and header naming parsers into tools/harness (perf)

## Why
Performance work. The owner's check-implementation=shell-steps-rust-parsers (sheet 2026-12-14-check-speed-design) puts parsers in Rust. scripts/wall-check.sh, with its test, and scripts/header.sh's naming checks are parsers written in awk, the slowest of the remaining check steps (DESIGN §5 stage 3 of task/check-speed, U-ZKIHKPRSIUMY22VY).

## Done-when
They are subcommands of tools/harness, check.sh and analysis.sh prepare the harness build and reach it through MORK_HARNESS, the awk is deleted, and the check's times are shown before and after.

## Notes
TODO
