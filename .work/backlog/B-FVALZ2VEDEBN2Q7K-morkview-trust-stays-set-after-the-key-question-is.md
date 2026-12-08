---
created: 2026-12-08
---

# B-FVALZ2VEDEBN2Q7K MorkView.trust stays set after the key question is answered

## Why
MorkView.trust is documented as none unless the state is Trusting or Untrusted (capi/src/state.rs), but answering the question leaves it set through Connecting, Connected and Closed. A client that reads the field by its doc shows a key question no longer asked.

## Notes
From the overarching review of 2026-12-08 (part 4). Clear it when the view leaves Trusting, with a C API test, or change the doc if the key is meant to stay visible.
