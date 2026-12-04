---
date: 2026-12-04
read_if:
  - you mark a C API function must-use or rely on C23 in the client
  - a (void) cast still warns, or a C23 version check fails under gcc
refs:
  - capi/cbindgen.toml
  - scripts/lint-c.sh
---

# L-RDP6KWSAT7XHW3CX Nodiscard and C23 depend on which compiler, attribute and Rust form you use

## Observation
gcc warns after a (void) cast on __attribute__((warn_unused_result)) but respects it on [[nodiscard]]. gcc 14 under -std=c23 reports __STDC_VERSION__ as 202000, so feature checks must test the feature (__has_c_attribute), and cbindgen's typed enum form, guarded by the version, applies only under clang. cbindgen puts its must_use attribute only on functions marked #[must_use = "…"] themselves, and clippy's double_must_use denies a bare #[must_use] on a function returning a must-use type.

## Why it matters
Each makes the check look present while it does not bite; only a negative control that must fail to compile proves it does.
