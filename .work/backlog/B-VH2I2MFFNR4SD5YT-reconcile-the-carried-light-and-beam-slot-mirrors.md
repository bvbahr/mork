---
created: 2026-12-12
---

# B-VH2I2MFFNR4SD5YT Reconcile the carried light and beam slot mirrors and job accounting

## Why
The two light paths mirror the same slots separately. carried_upload calls beams_upload while the beam shader depends on carried_tint and carried_eye. BeamLights retains whole MorkBeams, including borrowed pointers past the pump. The job figures also obscure the cost of each kind of light.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
From U-5DSCAMANDQYKV3QI. Reconcile the slot mirrors and dependency direction, keep only the pose data needed after upload, and consolidate the third shader stringify pair. Review cone jobs sharing light counters and time, and whether a completion after putting a beam away belongs in jobs_orphaned. Night DESIGN part 4's remaining drift belongs with B-HNIR3OZ6MEFIRBP4.
