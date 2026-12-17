---
created: 2026-12-17
---

# B-EXWTFXQ35LJRDH44 integrate cannot finish when another session pushes records on top

## Why
TODO: the need or problem, and who has it.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
2026-12-17: the owner's agent2 session pushed f50925b7 (records) onto main right after integrate pushed 54333a4c. integrate stopped at assert_origin before CI, prune and log, and a run again refuses ("origin's main … is not 54333a4c, nor behind it, nor its log commit"). Finished by hand with the harness's log-line. With two sessions pushing main, integrate should accept origin's main advanced from the integration commit by commits of records alone, log on top of it, and never push them as its own.
