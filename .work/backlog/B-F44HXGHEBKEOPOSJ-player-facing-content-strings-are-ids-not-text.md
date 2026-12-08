---

---

# B-F44HXGHEBKEOPOSJ Player-facing content strings become ids into per-language text

## Why
D-KXNRJ3JUHPPXMNEZ decided player-facing strings are ids into local text, added when a screen needs them; content still holds player-facing strings in place (decline and start-failure texts, UI labels), and the retrofit touches every entry and every script that names one, so it costs least while the entries are few.

## Notes
From the founding review's negative space (riff review-1, Lens 3); the choice between ids and text in place is settled. What is left is the implementation: the texts keyed by id with one text table per language in local content, and the entries and UI scripts naming ids, done as screens need them. Before content grows past the shared-world milestone.
