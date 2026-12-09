---
date: 2026-12-09
read_if:
  - you port a script from sh to bash or change a script's shell options
  - you add a trap that judges a run or ends a stamp
refs:
  - scripts/test.sh#suite_judge
  - scripts/lint-shell.sh
---

# L-NWQHQJYA2QWHR44C Moving dash scripts to bash changes errexit in command substitutions and runs the EXIT trap on a signal

## Observation
Moving dash scripts to bash changes two things beside pipefail. Bash's command substitution does not inherit `set -e`, as dash's did, so a failing command inside `$(…)` goes on unless `shopt -s inherit_errexit` is set. And bash runs the EXIT trap when a signal ends the script, which dash did not, so an EXIT trap that judges a run (test.sh's suite_judge) would judge a run a signal ended, unless the HUP, INT and TERM traps drop the EXIT trap before they exit.

## Why it matters
A run a signal ends stays unjudged (D-4DCUEZRCVRYPM5K4) only while test.sh's signal traps drop the judgement; a script ported from sh to bash keeps errexit inside command substitutions only with inherit_errexit, which scripts/lint-shell.sh asks of every script.
