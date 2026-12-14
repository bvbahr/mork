---
created: 2026-12-14
---

# B-R3AMA3BMODYYJ4LU A trust probe's every exit drains, and the refusal retry outlives Forget

## Why
A rejoin right after an orderly end is admitted by construction (D-76SZGSFVJWX72H5A), and a decline names the true reason (D-WKXBE4UQWRSC7MZS). `50d9573b` made that hold after a trusted probe only: a probe refused, left on a changed key, or given up still drops its endpoint without draining it, and the reconnect after Forget starts with no refusal retry, so a one-seat server can decline it as full while the server still holds the probe's place (D-PGXHPDFUMPM7NPDX: a changed key is refused, forgotten and re-probed).

## Done-when
- Every trust-probe exit (a changed key, an unknown key refused, an unknown key given up) waits for its endpoint to go idle before it emits its event.
- The refusal retry window after a probe carries across Forget then Connect, so the reconnect that follows retries `CONNECTION_REFUSED` as the trusted path does.
- A deterministic unit test beside `reconnecting_after_trust_does_not_hold_two_places_and_retries_refusal` pins each exit, and fails with the wait or the carried window removed.

## Notes
- Overarching review 48, finding 1. Exits: `core/src/net/client.rs#join` (`Judgement::Changed`) and `#session` (`trust_answered` returning `Some(false)` or `None`); the reconnect starts in `#drive` with `probe = None`.
- The server holds the place in `server/src/session.rs#serve_session` until `pending.establish()` wakes; a lost close holds it until the idle timeout or `content_patience_ms`.
