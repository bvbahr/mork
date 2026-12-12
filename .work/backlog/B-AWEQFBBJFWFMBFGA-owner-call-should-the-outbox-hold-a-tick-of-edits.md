---
created: 2026-12-12
needs: owner
---

# B-AWEQFBBJFWFMBFGA Owner call: should the outbox hold a tick of edits when the network task is late

## Why
Under host load a tick of 24 edits overflows a client's outbox when its network task runs late, and the dropped
datagrams are repaired from the digests a later tick. Whether that drop and repair is the intended price at load, or
the outbox's depth (`capacity.outbox`) should hold a tick's edits, is a capacity call that sets memory per seat
against repair traffic.

## Notes
- From task/roof-refetch (U-5LWE6ADEWBVUADWS), whose test now reports the drops instead of failing on them
  (L-WSVEY3N6VL7LSZIF).
- Asked on the next owner sheet.
