---
created: 2026-12-04
---

# B-62X67LUUJ2HQHUJN Run client and server on real Windows in CI

## Why
Windows was proven only under wine on a plain-UDP path, and the CRT mix of zig's runtime and Rust's Windows target never ran on real Windows. Quinn's default socket path and the msvcrt/UCRT mix need a real run.

## Notes
CI's windows job only cross-builds. A Windows runner that starts the server and a client, and runs the worldgen pin on the Windows build (D-276Z5EFVMZJ73CIW, from B-AHWO3UGEHHRWSBGY).
