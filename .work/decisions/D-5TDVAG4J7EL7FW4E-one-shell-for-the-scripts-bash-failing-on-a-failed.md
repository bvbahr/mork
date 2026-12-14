---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you add or change a file under scripts/, mise-tasks/ or .githooks/
  - check's shell rules or CI's shell analysis fails
refs:
  - scripts/lint-shell.sh
  - scripts/check.sh
  - scripts/analysis.sh
supersedes:
  - D-BICKFKUA46XDTJ2L
---

# D-5TDVAG4J7EL7FW4E One shell for the scripts: bash failing on a failed pipeline head, each a script or a library by git's recorded mode

## Context
The scripts were POSIX sh, which had no pipefail, while mise-tasks/setup and doctor were bash with `set -euo pipefail`: two shells, two rules. A failing pipeline head passed a glibc check (L-MVCDRJGC2CP2SOMY), and a script committed without its exec bit neither ran nor was linted, as the lint picked files by the working tree's mode. Whole-tree shellcheck later moved from the check to CI's Analysis step (task/check-speed).

## Decision
- One shell, bash, set to fail on a failed pipeline head and inside command substitutions.
- Git's recorded mode tells a script from a sourced library. The data files are named in scripts/lint-shell.sh.
- The shell and mode rules gate every commit, in the check. Shellcheck gates every CI run, in its Analysis step.

## Why
A failing pipeline head, or a failure inside a command substitution, then fails the script as any failing command does. A file whose recorded mode decides whether it runs and is linted fails loudly at the check, instead of silently guarding nothing. Bash is on every host, runner and bundle target mork runs on. Whole-tree shellcheck keeps its full coverage at the CI gate without charging its cost to every commit.

## Consequences
- A script that comes back from another branch as sh is refused by the check until it gains the bash lines and its mode.
- Pipelines that pipefail would break are rewritten rather than exempted.
- bash's errexit in command substitutions, and its EXIT trap on a signal, differ from dash's (L-NWQHQJYA2QWHR44C), which the suite's judgement follows.
- A shellcheck finding shows in CI's Analysis step, or locally with `mise run analysis`.
