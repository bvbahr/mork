---
created: 2026-12-23
---

# B-AI7EJK5DBOGAT423 Loose ends of the client's own tests: a GL error queue, a cave that did not settle, two untimed visits

## Why
Each can hang a check or hide a slow one.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- `client/src/light_check.c` empties the GL error queue without a bound; it runs only under `--check-light`.
- `glow-cave-day` did not settle on main in one run with software rendering.
- `window-ui` gained two client visits (a short memory, a refused store) that no counted run has timed (review 75, finding 3); it waits for a timed suite run.
