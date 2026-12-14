---
created: 2026-12-14
priority: '1'
---

# B-OTCHUS6JUEIIBV3F The impaired walk's no-actors phase can start with no cursor after a lost actors frame

## Why
Under 2% server-to-client loss on the rtt-100 link, `scenarios::walk`'s `lose_each_stream_of_the_tick` can fail at its no-actors phase with no stall. It failed once in 60 stress runs.

If `Actors` for the walk's last tick is lost, `settle` ends on a later tick. The rebase then takes `Why::Overtaken`, which clears the predictor's cursor. The next phase ignores actors, so nothing seeds a cursor again, nothing is shown ahead, and the check "shown apart from the told pose" fails. It predates predict-build: it came in with d0e41cac.

## Done-when
The phase seeds a cursor before it ignores actors, or it waits for one, and a stress run of the impaired walk shows no failure at this check.

## Notes
- server/tests/scenarios/walk.rs#lose_each_stream_of_the_tick
- Seen again 2026-12-14 on the merge of predict-build: SIGABRT at walk.rs:393, 'rtt-100: shown 0 m from a word that did not come', unmatched_overtaken 4.
