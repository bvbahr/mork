---
created: 2026-12-18
---

# B-GMWKGKJRQX5U3OZM Restore the walk and doll checks ignored under ope_0401 in active scenarios

## Why
The owner accepted these losses to keep the suite cheap (drive-calls/agent2-merge, merge-and-backlog, 2026-12-18). The walk and doll scenarios are ignored under ope_0401, and nothing else proves end to end what they checked.

## Done-when
Each check has an active home again, in suitable active scenarios (the clean and impaired checks need different link conditions):
- both walks: losing one or both tick streams, and prediction recovering;
- clean walk: leaving noclip inside a wall, and rejoining inside blocks (devtools requirements);
- impaired walk: pillar jumping and chained placement under loss;
- doll: two watchers see strikes on the edit tick, and a denied build cuts the builder's swing without showing watchers a strike.

## Notes
- Review 68 finding 2 (2026-12-18): the done-when above misses these live checks of the ignored scenarios. Clean walk: flight against a ceiling and landing through live admission and snapshots; crossing a wall removed during replay without a new stall; the shown position returned to authority when the world ends. Impaired walk: flight predicted above the server's word and settling exactly on landing; advancing through a breached wall and settling; two clients predicting placement on one voxel, at most one applied and the other judged Taken (world.rs:2481-2513 holds the clean-link half only). Doll: the remote walker's idle phase, floor contact and height, forward and reverse gait, strafe turn, held airborne phase and fade on landing, and pitch carried through the server. Each gets an active home or is named here as an active equivalent. scripts/suite-named.sh's description says 'the tests ignored under ope_0401' and should name the night and crowd group alone (D-4DCUEZRCVRYPM5K4).
