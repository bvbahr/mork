---
created: 2026-12-04
---

# B-XYSVP4URTRFDNMCE skelly-assets ships the composer's conformance fixtures in its release

## Why
mork builds the composer's conformance fixtures with node from skelly's reference only because skelly-assets does not ship them, so node is a prerequisite for that alone and the fixtures are not pinned by digest like the packs.

## Notes
Owner's call (2026-12-04): skelly-assets builds the fixtures and ships them in its release, verified by the pin's digest; mork builds them with node only until then. skelly-assets is the owner's repo, so the owner makes that change; mork then drops its node build and fetches them with the pin.
