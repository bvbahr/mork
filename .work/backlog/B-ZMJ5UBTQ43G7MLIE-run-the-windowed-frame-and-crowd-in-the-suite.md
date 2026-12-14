---
created: 2026-12-04
---

# B-ZMJ5UBTQ43G7MLIE The frame scenario draws in CI's Scenarios step

## Why
A broken frame or crowd draw path shows only on a deploy to the reference machine, after the merge; a short software-rendered run in the suite would catch it before.

## Notes
The frame scenario and the crowd run only through deploys to the reference machine; the suite draws the window without assets and the window UI (scripts/test.sh), never terrain or actors. A short software-rendered frame and crowd run in mise run test would catch a broken draw path before the reference machine does.
- task/ci-shots (merged cfe2f47): half met. doll-close and a 30-actor crowd draw on CI in the Scenarios step under llvmpipe, and a failed draw fails the run before merge; the frame scenario still runs only on the reference machine, and none of it is in the suite (scripts/test.sh).
- 2026-12-09 (backlog curation): the drawn scenarios stay in CI's Scenarios step, the named run outside the suite's 120 s that D-4DCUEZRCVRYPM5K4 provides for a test that cannot fit; the suite has no room for them. Left: the frame scenario joins that step, short and software-drawn. task/pitch's pitch.sh and doll-proportions' doll-grounded.sh join the same step on their branches.
- 2026-12-14 (S7a, harness-frame-checks): doll-grounded.sh is gone; the check runs as `harness run doll-grounded`, in CI's Scenarios step.
