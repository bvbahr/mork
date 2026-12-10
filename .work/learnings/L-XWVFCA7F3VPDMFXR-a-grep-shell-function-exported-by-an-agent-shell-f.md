---
date: 2026-12-10
read_if:
  - a scripts/ check that pipes into grep flakes only from an agent shell
  - you call grep from a script under pipefail
refs:
  - scripts/budget.sh#budget_run_measures
---

# L-XWVFCA7F3VPDMFXR A grep shell function exported by an agent shell flakes scripts' grep checks under pipefail

## Observation
Claude Code's shells export a `grep` function (an ugrep wrapper) into child bash, so a script's bare `grep` is that function, not the binary. Under pipefail the `--list | grep -qxF` check in the ref failed with exit 2 in about 13 of 300 runs from an agent shell (found by task/deploy-fetch on deb15); the same script run from a plain login shell did not.

## Why it matters
A flake in a scripts/ test that only an agent reproduces may be the shell, not the code: rerun it from a plain shell before chasing it. Calling `command grep` in scripts would make them immune. It stops being true when the harness stops exporting the function.
