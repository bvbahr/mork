---
created: 2026-12-07
---

# B-A4FEX2CXGOYDFNLH (perf) Box or split the control reader's large message variants

## Why
The control reader's channel carries 328-byte items in 10.5 KB blocks because of its largest variants.

## Notes
perf. The session's inbound channel (core/src/net/server.rs, INBOUND_MESSAGES) carries protocol Message values, each as large as the largest variant. Box or split the large variants, then measure the item and block sizes again.
