---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you add or change a file under scripts/, mise-tasks/ or .githooks/
  - check's shell analysis step fails
refs:
  - scripts/lint-shell.sh
  - scripts/check.sh
---

# D-BICKFKUA46XDTJ2L One shell for the scripts: bash with set -euo pipefail and inherit_errexit, each a script or a library by git's recorded mode

## Context
The scripts were POSIX sh, which had no pipefail, while mise-tasks/setup and doctor were bash with `set -euo pipefail`: two shells, two rules. A failing pipeline head passed a glibc check (L-MVCDRJGC2CP2SOMY), and a script committed without its exec bit neither ran nor was linted, as the shellcheck step picked files by the working tree's mode.

## Decision
- Every script under scripts/, mise-tasks/ and .githooks/ is bash: `#!/usr/bin/env bash` first, then `set -euo pipefail` and `shopt -s inherit_errexit` before any other command.
- Every file there is exactly one of: a script, mode 100755; a library, sourced and never run, mode 100644 with `# shellcheck shell=bash` first; or mise-tasks/prerequisites.tsv, the one data file.
- The mode is the one git records, not the working tree's. scripts/lint-shell.sh holds both rules and lints every script and every library on its own with shellcheck; it is check's "shell analysis" step.

## Why
A failing pipeline head, or a failure inside a command substitution, then fails the script as any failing command does. A file whose mode decides whether it runs and is linted fails loudly at check instead of silently guarding nothing. Bash is on every host, runner and bundle target mork runs on.

## Consequences
A script that comes back from another branch as sh is refused by check until it gains the bash lines and its mode. Pipelines that pipefail would break are rewritten rather than exempted. bash's errexit in command substitutions and its EXIT trap on a signal differ from dash's (L-NWQHQJYA2QWHR44C), which the suite's judgement follows.
