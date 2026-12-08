---
created: 2026-12-04
---

# B-ILFRAXOYHAXA7BER Upstream notes for Janet, for the owner to file

## Why
Found while hardening the Janet UI host; the owner files issues on other projects, never agents.

## Notes
- The VM's shift instructions (src/core/vm.c:866-878 at 53ca988e) do not check the shift amount: plain source such as (blshift 1 100) shifts a 64-bit value by more than 63 bits, undefined behaviour that UBSan reports.
- JANET_NO_THREADS gates nothing: threads come from ev, so the flag misleads embedders.
- Owner, 2026-12-08: keep it.
