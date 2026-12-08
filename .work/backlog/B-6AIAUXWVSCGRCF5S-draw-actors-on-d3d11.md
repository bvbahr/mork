---
created: 2026-12-04
---

# B-6AIAUXWVSCGRCF5S Draw actors on D3D11

## Why
Windows is a target (D-ZUBHZMHMKQ6HQSFA), and its client draws no actors, so a player on Windows sees an empty world around them.

## Notes
The Windows client composes no actors: only the GL backend has actor shaders, so D3D11 leaves them out with a message. Port the instanced palette draw and its GPU spans, and check it on a Windows host (B-SIW5V72F2LDQBZB5).
