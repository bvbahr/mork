---
created: 2026-12-11
---

# B-NDUF6IGMNBTIMFDF A capped view rung run knows whether its client and server ended well

## Why
The view trial caps a void rung run (`capped-join`, `capped-whole`) without knowing whether its client and server ended well: the frame judge (`frames::judge`, called by the harness's frame runs) voids before it reads the run's status (D-V5L3RY3OGNJDL3DT), and the stamp does not keep it. Until it is fixed, a client or server that failed with the view not whole reads as the machine's view limit; for `capped-whole`, three in a row makes that less likely, not impossible.

## Notes
The run's status kept beside its void verdict, where the driver can read it, closes it; the driver then caps only a run whose processes ended well. From task/view-unwhole's review (finding 1). Related: D-V5L3RY3OGNJDL3DT's Consequences (a startup failure is carried as the run's status).
