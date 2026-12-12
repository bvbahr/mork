---
date: 2026-12-11
read_if:
  - you deploy to the reference machine while working in the same checkout
  - a deploy's stamp refuses its build, or a local test finds a binary missing
  - you edit or commit while the local suite is building
  - a suite build reports that the checkout moved
refs:
  - scripts/deploy.sh
  - scripts/test.sh#prepare
  - scripts/build.sh#built_from
  - tools/harness/src/identity.rs#unmoved
---

# L-7AXGZLQWRJYLKZRV A deploy shares its checkout's build folder and stamp, so nothing else runs or commits there meanwhile

## Observation
In task/check a commit made while a deploy from the same checkout was building had the deploy's stamp refuse the bundle, the checkout no longer the code the build recorded; another deploy then found the build half done; and a local `mise run test` run beside the deploys found the client binary missing while a deploy rebuilt it. In task/text-ids even a comment correction during the local suite's build made the build stamp refuse the changed checkout. Neither failure needed a defect in the code being tested.

## Why it matters
A deploy and a local suite both build against a recorded checkout identity, so an edit or commit during the build can invalidate it even when it cannot affect behaviour. Leave the checkout unchanged until the run returns, and run a deploy alone there, since it also shares the build folder with local checks and tests.
