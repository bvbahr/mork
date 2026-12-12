---
created: 2026-12-12
needs: owner
---

# B-AWEQFBBJFWFMBFGA Owner call: should the outbox have more headroom for late network tasks?

## Why
The roof's laying desk takes twice the base desk's requests per tick. Under host load its run showed outbox drops beside column repairs. The aggregate drop counter does not say which datagrams were lost or how many ticks the network task was behind. D-NQZOY45L24TQMRQ7 specifies counted drops and digest repair. Whether more room per seat is worth less repair traffic is the owner's capacity call.

## Notes
- From task/roof-refetch (U-5LWE6ADEWBVUADWS), whose test now reports the drops instead of failing on them
  (L-WSVEY3N6VL7LSZIF).
- Review 44, finding 2: the premise corrected.
- On the owner sheet drive-calls/review-44.ask.json (question outbox-room).
- owner (2026-12-12, review-44 outbox-room): keep — 64 with counted drops and digest repair (D-NQZOY45L24TQMRQ7); reopen only with repair-traffic figures.
