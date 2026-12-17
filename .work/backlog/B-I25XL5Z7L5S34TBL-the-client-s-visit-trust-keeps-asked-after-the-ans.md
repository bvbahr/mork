---
created: 2026-12-18
---

# B-I25XL5Z7L5S34TBL The client's Visit.trust keeps Asked after the answer while its comment says none otherwise

## Why
The client copies the core's trust verdict into its own `Visit.trust` at Trusting and Untrusted (client/src/visit.c), and its comment (client/src/visit.h) says it is none otherwise, but after the player answers it keeps `Asked`. Nothing breaks today, as its readers (client/src/ui_window.c) check only Changed and Refused; the comment misleads the next reader who checks for Asked. The core's own field was fixed by task/trust-field (U-RYXZ5JIGBGOWWTKX).

## Done-when
- `Visit.trust` is none whenever the visit's state is neither Trusting nor Untrusted, or its comment says what it holds

## Notes
Found by trust-field's unit review (2026-12-18).
