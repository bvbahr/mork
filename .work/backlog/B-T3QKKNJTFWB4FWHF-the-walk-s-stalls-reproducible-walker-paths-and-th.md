---
created: 2026-12-11
---

# B-T3QKKNJTFWB4FWHF The walk's stalls: reproducible walker paths, and the loads a falling walker outruns

## Why
`walk.steps_stalled` in the measured world scenario is reported, not judged, because which walker takes which path follows when the host let each join and send, so a stall came at random (2 steps in run 20261211T085812Z, 0 in others, on unchanged code). Seat and start each walker at a fixed tick so a stall is the same on every host and can be judged again; and fix the cause: a walker falling a chunk every 6 to 8 ticks outruns the loads the base content allows when another walker loads too (its next face 25 chunks at 6 a tick plus `load_ticks`), whose levers are `chunk_loads_per_tick` or the vertical reach for a falling walker (D-EPAZAW7B2F6GAWUE). From slice/test-shape (U-ZNOMEY6DKQTPHO2G), its probes in Evidence.

## Notes
- D-4CXQJOFPTWSCCYRH:24 says eight diverging walkers on the reference machine "were stalled on none of 2400 walking ticks", a past measurement these stalls stand beside; whoever fixes the cause corrects or confirms that sentence. Overarching review 36, finding 8.
- Overlaps with B-RYL5F5QJP5ZZPOPD (`world::crowd` 2 m walker stall under load): investigate both together when fixing walker reproducibility in `server/tests/support/world.rs`.
