---
created: 2026-12-12
---

# B-ZLEIEQYW7GMNR3LV Apply the clean-link delivery rule to the world edit and dig scenarios

## Why
Two clean-link scenarios still require lossless datagram delivery: the edit scenario (`server/tests/world.rs:283-289`) asserts every edit arrived as an applied edit at every client and that no chunk was refetched, and the dig scenario (`:1631-1634`) asserts no refetches because "nothing was lost", its count including columns. A clean link means no injected impairment, not reliable delivery (L-WSVEY3N6VL7LSZIF): the outbox may drop datagrams (D-NQZOY45L24TQMRQ7) and versioned state is authoritative with events a fast path (D-X64KZJS6PXJEYSZI). Sending less traffic than the roof does not give them a reliable channel.

## Notes
- From overarching review 44, finding 3. A contradiction with the learning, not evidence that either test has flaked.
- Keep the state-agreement checks (`world.rs:141-156,211-212,1542-1558`); report delivery figures and judge only the invariants that loss cannot break, as task/roof-refetch did for the roof (`world.rs#lay_and_lift`).
- task/suite-headroom (U-IXPNAXXWYP56L62F) made the edit scenario's `edit_chunks` ask its 12 edits together, so a burst now leans harder on this assumption: a flake there (an edit not applied, a chunk refetched on the clean link) points here first.
