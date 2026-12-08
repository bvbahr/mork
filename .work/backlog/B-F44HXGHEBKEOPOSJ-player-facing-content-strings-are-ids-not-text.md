---
created: 2026-12-08
---

# B-F44HXGHEBKEOPOSJ Player-facing content strings are ids, not text

## Why
Content holds player-facing strings (refusal texts, UI labels), and a retrofit to localisation touches every entry and every script that names one. Keying them by id costs least while the entries are few.

## Notes
From the founding review's negative space (riff review-1, Lens 3), never recorded until the records sweep of 2026-12-08. Decide before content grows past the shared-world milestone: strings keyed by id with one text table per language, or text in place with a later extraction pass.
