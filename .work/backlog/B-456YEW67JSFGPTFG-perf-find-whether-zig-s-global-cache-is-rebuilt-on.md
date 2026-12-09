---
created: 2026-12-09
---

# B-456YEW67JSFGPTFG perf: find whether zig's global cache is rebuilt on every CI runner

## Why
About 45 s of CI's build linux comes after cargo, on first-party C and links, with the vendor objects already cached.

## Notes
If zig's per-target libc, libunwind and compiler-rt are rebuilt each run, cache zig's global cache dir. Evidence: suite-lead-time's after-O2 Evidence.
