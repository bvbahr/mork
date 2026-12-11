---
created: 2026-12-11
---

# B-NDUF6IGMNBTIMFDF A capped view rung run knows whether its client and server ended well

## Why
The view trial caps a void rung run (`capped-join`, `capped-whole`) without knowing whether its client and server ended well: frames_judge voids before it reads the run's status (D-V5L3RY3OGNJDL3DT), and the stamp does not keep it. Until it is fixed, a client or server that failed with the view not whole reads as the machine's view limit; for `capped-whole`, three in a row makes that less likely, not impossible.

## Notes
The run's status kept beside its void verdict, where the driver can read it, closes it; the driver then caps only a run whose processes ended well. From task/view-unwhole's review (finding 1). Related: B-QCG4VN2KZZ4TX5TD's contract, now in task/gate-startup (U-QPR3VNMTXEODUXE4), which carries a startup failure as the run's status.
