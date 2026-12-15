---
created: 2026-12-12
---

# B-727M7VPJTBSFC2YC Diagnose a clean dig round with no applied builds

## Why
The clean-link dig test failed with “round 1 changed nothing” when every build was ignored or denied. The round did not exercise the intended change.

## Notes
- task/flake-hunt: trace the build outcomes and server edits_applied in server/tests/world.rs, module dig. This concerns whether a change was made, not whether clients received it without a refetch (B-ZLEIEQYW7GMNR3LV, not pursued; its pointer is L-WSVEY3N6VL7LSZIF).
