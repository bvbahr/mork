---
created: 2026-12-07
---

# B-5ZGZAWETLHGSLQQG (perf) The control stream's reader channel carries smaller items

## Why
The session's inbound channel (core/src/net/server.rs, INBOUND_MESSAGES) carries protocol Message values, each as large as the largest variant, so the reader's channel carries 328-byte items in 10.5 KB blocks because of the protocol's largest variants.

## Notes
- Merged from B-A4FEX2CXGOYDFNLH: box or split the large variants, then measure the item and block sizes again. Suggested: a control-only message type, which leaves out the server-to-client variants; box or split what is left.
- The refusal at the tag, once this item's first half, is done: the control reader reads through read_frame_if with its own tag set (core/src/net/server.rs#a_client_sends), so a client cannot have the server buffer a message it would only refuse (checked in the 2026-12-15 backlog cull).
- Deferred (2026-12-15 backlog cull): no game milestone is blocked by the channel's item size; pick it up when a public server's heap or the network runtime's memory is judged.
- The join's deadline is D-KYR4DJWGXA6T6D4N's; the connection cap landed in closed `task/net-heap`, and Quinn's endpoint queue stays unmeasured until a problem shows (D-BAAAVMG4ECFKHPOK).
