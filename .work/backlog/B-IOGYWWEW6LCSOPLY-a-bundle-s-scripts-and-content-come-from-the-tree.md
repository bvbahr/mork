---
created: 2026-12-09
priority: '2'
---

# B-IOGYWWEW6LCSOPLY A bundle's scripts and content come from the tree its provenance names

## Why
scripts/bundle.sh checks only that the three binaries' identities agree, then compiles content and copies run scripts from the checkout as it is when bundling, checked against nothing. An edit between build and bundle runs under the old name, though bundle.sh and deploy.sh say the bundle names the code the build recorded, and D-RD4M4XKIL3AKTVZI makes a result without the code it measured not a measurement. A bundle's stamp says `checkout none`, so a moved checkout is neither recorded nor refused (D-APOFYGVUKEGASUON covers runs in a checkout only).

## Notes
- Overarching review 12, finding 3 (Fable-verified).
- bundle.sh refuses when `stamp.sh identity` differs from the recorded identity, checked before and after collecting; deploy.sh bundles straight after building, so it costs nothing there. D-APOF gains a sentence when it lands.
- Test: editing a run script or the content set after the build stops the bundle.
