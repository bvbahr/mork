---
created: 2026-12-11
---

# B-Y2USTBOURUFGQ3NX actors-pump's spikes above the floor-clock median on the reference machine

## Why
Above the floor-clock median actors-pump spikes up to 1.55 times on the reference machine, and the limits trial's 3.4 and 4.9 ms at 192 actors were not reproduced on 2026-12-11 (task/pump-worst). Worst frame binds the actors' limit, so an unexplained spike can move it.

## Notes
- perf: At 8fc9e5ef97 the crowd broke once in five runs at each of 192 and 256 (3.38 and 3.20 ms on actors-pump) despite steady percentiles (L-3JBCEEU4W7AHIAAA). The counted bench at 8b8614d4e5 found extra cycles per instruction in six isolated breaches and none on repeat (L-4PD3W3AQA7PIVYPG). Identify their source and whether it explains the crowd's worst frames. After any fix rerun 192 and 256 on the reference machine; 128 stands meanwhile, not a cap (D-NDLPFZEBKPAENHEZ).
- Candidates: interrupt time this kernel charges to the interrupted thread; a busy hyperthread sibling.
- Logs: in the build host's scratch, named after U-PAZSVJZ3RHP6ZTM2, under `logs`.
- 2026-12-12 (slice/limits, the owner's pump-first): the pump's time varies with the host; the cause is not established. Crowd runs on the reference machine with the frame rows and the thread's scheduler counts: at 192 actors two measured spikes (2,404 and 2,359 us, against a 1.75 ms floor-clock mode) had no preemption, page fault or cpu change, and actors-script slowed 1.35 and 1.60 times with them; at 256 a measured 2,404 us pump had one involuntary switch; neither measured window reached 3 ms, and the earlier breaking frames were not observed with these counters. The pump alone (world.sh actors_pump::bench, 20,000 pumps a rung after 5 ms idle, one thread, no server or GPU): 192 actors max 3,559 and 2,581 us (1 and 0 over 3 ms), 256 actors max 3,932 and 3,340 (3 and 5 over). Open: interrupts, a busy hyperthread, cache effects, shared actor data, clock transitions; neither clock nor cycles were measured in these first runs (before the owner opened the counters). The bench now counts pumps over a fixed 3 ms. Evidence: slice/limits' STATE.
