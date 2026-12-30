---
date: 2026-12-29
read_if:
  - a build or script fails once and passes at the next try
  - you write a pipe into head or grep -q, or an assignment with more than one command substitution, in scripts/
refs:
  - scripts/env.sh#compiler_identity
---

# L-OTPIN4RVVYZATU7H A builtin piped into head can die without a word, and an assignment of several substitutions hides it

## Observation
Under `pipefail`, a shell builtin piped into a reader that ends early (`printf … | head -n 1`) is now and then killed by the closed pipe: bash writes line by line, and `head` may be gone before the second line. Measured on the loaded agents' host: 2 of 12,000 calls ended in status 141, with nothing written anywhere. Beside it, an assignment that holds several command substitutions takes the last one's status alone, so `set -e` with `inherit_errexit` did not stop the build that lost a list of objects this way.

## Why it matters
Together they made the sanitizer build fail to link once in a great while, for want of all of Dear ImGui, far from the cause and gone at the next try. A failure that a second run cures still has a cause: look for a status nobody read.
