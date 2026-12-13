---
created: 2026-12-11
---

# B-YQYKVBXID4UQALRM Cut the actors composer's cycles per actor

## Why
Perf. The pump costs about 7,000 cycles per actor (task/pump-worst). At the reference machine's floor clock, where the 3 ms per-system rule is judged, every cut raises the actors' limit in proportion: about 330 actors by p50 and 256 by worst frame today, with 128 standing as the working reference while spikes are investigated (`D-NDLPFZEBKPAENHEZ`, `B-Y2USTBOURUFGQ3NX`).

## Notes
- Profile `core/src/actors/` posing and palette assembly (`capi/src/actors.rs`) to cut cycles per actor; measure against the reference machine's `actors` trial and `B-Y2USTBOURUFGQ3NX`.
- Replaces deleted `B-3FGUTOQCAHMLI2S6` (`D-CBCY4M2MH23FPM7A`).
