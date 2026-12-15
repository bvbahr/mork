---
created: 2026-12-12
---

# B-VH2I2MFFNR4SD5YT Reconcile the carried light and beam slot mirrors and job accounting

## Why
The two light paths mirror the same slots separately. carried_upload calls beams_upload while the beam shader depends on carried_tint and carried_eye. BeamLights retains whole MorkBeams, including borrowed pointers past the pump. The job figures also obscure the cost of each kind of light.

## Done-when
- A test reuses a slot while a cone job is outstanding in the replica and shows the new tenant cannot inherit the old tenant's result.
- capi/tests/c_api.rs pins mork_core_beams and MorkBeam's C layout.

## Notes
From U-5DSCAMANDQYKV3QI. Reconcile the slot mirrors and dependency direction, keep only the pose data needed after upload, and consolidate the third shader stringify pair. Review cone jobs sharing light counters and time, and whether a completion after putting a beam away belongs in jobs_orphaned.
- Absorbed B-QAZ3Z3VGDLT6MFM5: withdrawing and re-wielding on one actor does not test a different tenant taking its slot before delivery, and a server scenario reading the beam does not pin the C layout; both are the Done-when lines above.
