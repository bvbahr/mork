---
date: 2026-12-11
read_if:
  - you deploy to the reference machine while working in the same checkout
  - a deploy's stamp refuses its build, or a local test finds a binary missing
refs:
  - scripts/deploy.sh
---

# L-7AXGZLQWRJYLKZRV A deploy shares its checkout's build folder and stamp, so nothing else runs or commits there meanwhile

## Observation
In task/check a commit made while a deploy from the same checkout was building had the deploy's stamp refuse the bundle, the checkout no longer the code the build recorded; another deploy then found the build half done; and a local `mise run test` run beside the deploys found the client binary missing while a deploy rebuilt it. Nothing failed for the code.

## Why it matters
A deploy builds into the checkout's build folder and stamps the checkout's commit, so in that checkout it is run alone: no commit, no local test or check, until its build is done and its logs are back. Comparisons and reruns are sequenced in one background shell, with commits between them.
