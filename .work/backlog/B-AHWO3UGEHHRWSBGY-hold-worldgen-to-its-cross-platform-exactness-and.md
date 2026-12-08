---
created: 2026-12-04
---

# B-AHWO3UGEHHRWSBGY Hold worldgen to its cross-platform exactness and version it

## Why
D-276Z5EFVMZJ73CIW makes worldgen bit-exact across platforms and D-D6P6OYIFXHKOTV7Z puts its version in save identity, but nothing tests the first and no code holds the second. Review F12 (.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-whole-picture.md).

## Notes
WORLDGEN_VERSION and the golden pin exist (core/src/world/worldgen.rs). What is left is running the pin on a Windows build, which needs a real Windows run (B-62X67LUUJ2HQHUJN).
