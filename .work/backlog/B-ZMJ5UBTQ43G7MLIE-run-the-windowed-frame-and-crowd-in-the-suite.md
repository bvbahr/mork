---
created: 2026-12-04
---

# B-ZMJ5UBTQ43G7MLIE Run the windowed frame and crowd in the suite

## Why
A broken frame or crowd draw path shows only on a rob1 deploy, after the merge; a short software-rendered run in the suite would catch it before.

## Notes
The frame scenario and the crowd run only through rob1 deploys; the suite draws the window without assets and the window UI (scripts/test.sh), never terrain or actors. A short software-rendered frame and crowd run in mise run test would catch a broken draw path before rob1 does.
- task/ci-shots (merged cfe2f47): half met. doll-close and a 30-actor crowd draw on CI in the Scenarios step under llvmpipe, and a failed draw fails the run before merge; the frame scenario still runs only on rob1, and none of it is in the suite (scripts/test.sh).
