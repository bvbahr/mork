---
status: accepted
date: 2026-12-09
read_if:
  - you add a run to bundle-run.sh, or change what a bundle ships
refs:
  - scripts/bundle.sh
  - scripts/bundle-run.sh
  - scripts/build.sh
  - scripts/content.sh
---

# D-PWALBU6IOERJVPIA A bundle ships what a built checkout holds, by rule

## Context
A deploy ships a bundle to the reference machine, and each run bundle-run.sh offers there needs some of what a checkout builds. client-test needed client-other-digest, which the bundle did not ship, and the first fix added a check that read each run's needs from its script text.

## Decision
- A bundle ships what a built checkout holds, by rule: every script under scripts/ and every file the linux build made, never a list kept per run.
- A run bundle-run.sh offers finds what its script finds in a checkout, where the suite runs it; its proof on the target is its deploy.
- The build clears its own output folder's files when it starts, so nothing from an earlier build ships under this build's identity, and every program it ships is held to the glibc floor. The content root, which a bundle also ships whole, is held to the same rule by mork-content: a run leaves it holding the sets it compiled (D-4YGMDV6C6WHJW46H); a folder there without its marker is not its own and ships as it is.

## Why
A list of what each run needs is a second statement of what the scripts already say, and it drifts. Rejected: a check reading each run's needs from the script text (it missed sets passed as arguments, the unpacked assets and measure.env while its own test passed), and a table of needs per run.

## Consequences
- The bundle carries some programs no offered run uses (ui-test, unit-test, window-close): 214M against 174M.
