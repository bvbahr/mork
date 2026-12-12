---
created: 2026-12-11
---

# B-Y2USTBOURUFGQ3NX actors-pump's spikes above the floor-clock median on the reference machine

## Why
Above the floor-clock median actors-pump spikes up to 1.55 times on the reference machine, and the limits trial's 3.4 and 4.9 ms at 192 actors were not reproduced on 2026-12-11 (task/pump-worst). Worst frame binds the actors' limit, so an unexplained spike can move it.

## Notes
- Candidates: interrupt time this kernel charges to the interrupted thread; a busy hyperthread sibling.
- Logs: in the build host's scratch, named after U-PAZSVJZ3RHP6ZTM2, under `logs`.
- 2026-12-12 (slice/limits, the owner's pump-first): the spikes are the host's. Crowd runs on rob1 with the frame rows and the thread's scheduler counts: spike frames (2.1 to 2.5 ms against a 1.75 ms floor-clock mode at 192) had no preemption, page fault or migration, and actors-script slowed with the pump while the other main-thread systems did not. The pump alone (world.sh actors_pump::bench, 20,000 pumps a rung after 5 ms idle, one thread, no server or GPU): 192 actors max 3,559 and 2,581 us (1 and 0 over 3 ms), 256 actors max 3,932 and 3,340 (3 and 5 over 3 ms); the slow pumps' numbers differ run to run and pace to pace, so it is not the crowd's data. What the host does is unshown (perf is closed on rob1). The bench now counts pumps over 3 ms. Evidence: slice/limits' STATE.
