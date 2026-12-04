---
date: 2026-12-04
read_if:
  - you run ASan, TSan or UBSan over the Rust core
refs:
---

# L-YMAFKCETO3CW6YWL Rust sanitizers on stable need RUSTC_BOOTSTRAP, build-std and rust-src, and sanitizer runs need negative controls to mean anything

## Observation
The worker spike (spike/workers/scripts/test.sh at 51974f1) ran ASan and TSan over the Rust core on the stable toolchain only with RUSTC_BOOTSTRAP=1, -Zbuild-std and the rust-src component, linked by gcc. ASan did not see a write into the harness's own guard zone until the guards were poisoned; each sanitizer got a control that must make it report. std's Mutex and Condvar do not allocate, so they pass the frozen-allocation check.

## Why it matters
A clean sanitizer run shows only that nothing was found; without a planted fault it reports, it may be seeing nothing at all.
