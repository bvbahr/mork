---
created: 2026-12-09
---

# B-EGT3K2FIHTYBU37E Size the worker queues apart from MAX_SLOTS, so the view distance can grow past 128 m

## Why
A client holds at most MAX_SLOTS (16,384) chunk slots and that constant also sizes the worker queues, so every view distance past 128 m is rejected by content on every machine; the server's MAX_SUBSCRIPTIONS (65,536) also refuses 320 and 384 m. D-CBCY promises a stronger machine sees farther.

## Notes
Size the worker queues apart from MAX_SLOTS so the cap can rise without growing the queues with it. Depends on the owner's view-rungs call on the review-9 sheet (overarching review 9, finding 1).
