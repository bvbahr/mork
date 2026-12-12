---
created: 2026-12-12
---

# B-QAZ3Z3VGDLT6MFM5 Test cone job slot reuse and the C beam layout

## Why
Withdrawing and re-wielding on one actor does not test a different tenant taking its slot before delivery. A server scenario reading the beam also does not pin the C layout.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
From U-5DSCAMANDQYKV3QI. Exercise slot reuse with a cone job outstanding in the replica and verify the new tenant cannot inherit the result. Cover mork_core_beams and MorkBeam's layout in capi/tests/c_api.rs.
