---
created: 2026-12-13
---

# B-VY64GJPHDZBU4LQQ A Windows cross-target clippy with warnings denied stops at owner_only's unnecessary wraps

## Why
`core/src/net/trust.rs#owner_only` returns a result it can never fail on non-Unix targets, so a Windows GNU clippy run with warnings denied stops there before reaching anything else. The project's check does not run that combination, so new Windows-only warnings go unseen.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Seen in slice/persist (U-HKUYPFM3MGI22KKB), task 2; pre-existing.
- Pull rule: when a cross-target clippy joins the check, or next time trust.rs is touched.
