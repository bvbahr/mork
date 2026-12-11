---
created: 2026-12-11
---

# B-Y2USTBOURUFGQ3NX actors-pump's spikes above the floor-clock median on the reference machine

## Why
Above the floor-clock median actors-pump spikes up to 1.55 times on the reference machine, and the limits trial's 3.4 and 4.9 ms at 192 actors were not reproduced on 2026-12-11 (task/pump-worst). Worst frame binds the actors' limit, so an unexplained spike can move it.

## Notes
- Candidates: interrupt time this kernel charges to the interrupted thread; a busy hyperthread sibling.
- Logs: in the build host's scratch, named after U-PAZSVJZ3RHP6ZTM2, under `logs`.
