---
created: 2026-12-04
---

# B-6XWLL7VQ4ZOYB7SF Static analysis the foundation left out

## Why
D-EXHBTKQYWWCHTYMC names clang-tidy for the client, and the sim's determinism (D-276Z5EFVMZJ73CIW) has no check that keeps wall-clock time and unseeded RNG out of it.

## Notes
clang-tidy in mise-tasks/check within its budget; a crate-level clippy disallowed-methods list for the sim crate when it exists.
