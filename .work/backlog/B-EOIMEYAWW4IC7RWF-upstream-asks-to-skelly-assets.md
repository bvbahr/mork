---
created: 2026-12-04
---

# B-EOIMEYAWW4IC7RWF Upstream asks to skelly-assets

## Why
Every native consumer of skelly-assets works around these gaps in its own loader; the core is meant to handle asset quirks once (D-WAITJHUJJGGWCIPM), and fixing them upstream removes the workarounds for all of them.

## Notes
Every native consumer works around these today:
- a JSON Schema for manifest, body and clips;
- body bounds and walk speed in the manifest;
- opaque vertex alpha;
- muzzle and grip sites on guns.
They are raised in the skelly-assets repo, not fixed in mork. Asks to skelly itself, the reference engine, are B-VT5VQWEWPKRW2DZA.
- Absorbed B-XYSVP4URTRFDNMCE, the conformance fixtures (owner's call, 2026-12-04): skelly-assets builds the composer's conformance fixtures and ships them in its release, verified by the pin's digest. skelly-assets is the owner's repo, so the owner makes that change; mork builds them with node from skelly's reference only until then, then drops its node build and fetches them with the pin.
