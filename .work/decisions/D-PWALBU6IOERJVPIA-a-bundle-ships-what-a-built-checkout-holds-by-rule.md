---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you add a script that builds a checkout, or reads what a build made while another may run
  - you add a run to bundle-run.sh, or change what a bundle ships
refs:
  - scripts/env.sh#build_lock_take
  - scripts/bundle.sh
  - scripts/deploy.sh
  - scripts/bundle-archive.sh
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
- The build clears its own output folder's files when it starts, so nothing from an earlier build ships under this build's identity, and every program it ships is held to the glibc floor. The content root, which a bundle also ships whole, is held to the same rule by mork-content: a run leaves it holding the sets it compiled (D-AMIDXHPWYNKEHYTE); a folder there without its marker is not its own and ships as it is. Two builds of one checkout never run at once, since each clears what the other reads: build.sh holds build_lock (env.sh) across a build and bundle.sh across its read of what the build made, so a second waits. A run that reads a build (the suite, play, the measured runs) holds nothing: a build of the same checkout under it clears what it reads. A bundle is of the build its caller made (deploy.sh, bundle-archive.sh): the caller does not hold the lock between its build and its bundle, but its build hands it the identity it recorded while still holding the lock, and bundle.sh waits for a build that came after and refuses it if it is of other code than that identity names. A set is put in the content root only once validated, so a set that fails ships no folder.

## Why
A list of what each run needs is a second statement of what the scripts already say, and it drifts. Rejected: a check reading each run's needs from the script text (it missed sets passed as arguments, the unpacked assets and measure.env while its own test passed), and a table of needs per run.
A bundle of a later build of moved code is truthfully named but not what its caller built. Rejected: holding build_lock across deploy's build and bundle, as build.sh and bundle.sh each take it themselves and would wait on their caller; and the caller reading the identity files once its build ended, which a later build may have cleared or replaced by then.

## Consequences
- The bundle carries some programs no offered run uses (ui-test, unit-test, window-close): 214M against 174M.
