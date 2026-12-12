---
phase: finalize
parent: U-EYF5V55I3D7NBFHE
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - every player-facing string the content holds today (decline and start-failure texts, UI labels) is an id; a test fails on a player-facing string left in place
  - one text table per language in local content holds the texts by id, with a test that every id an entry or UI script names resolves in the base language
  - the client shows the same texts as before, checked by the existing UI and join tests
  - mise run check and mise run test pass; branch CI passes
---

# task/text-ids

## Purpose
Keep player-facing words in one local table per language before the base screens and entries grow.

## Scope
In: text in local entries and the base Luau UI, its typed load and tests.
Out: new translations, language picker, formatting engine, and text outside content.

## Context & constraints
Use the existing content key grammar and local load; neither scripts nor words belong to a server's payload or cache. No new Luau built-ins.

### Origin
Promoted from backlog: B-F44HXGHEBKEOPOSJ Player-facing content strings become ids into per-language text

### Why
D-KXNRJ3JUHPPXMNEZ decided player-facing strings are ids into local text, added when a screen needs them; content still holds player-facing strings in place (decline and start-failure texts, UI labels), and the retrofit touches every entry and every script that names one, so it costs least while the entries are few.

### Notes
From the founding review's negative space (riff review-1, Lens 3); the choice between ids and text in place is settled. What is left is the implementation: the texts keyed by id with one text table per language in local content, and the entries and UI scripts naming ids, done as screens need them. Before content grows past the shared-world milestone.


## Next
Lead: verify the checkout test adjustment, record the Harvest on main and close the unit. All criteria passed on 1c139064.

## Evidence
- Inventory (ids below in `mork.ui`; exact previous words in `content/local/en.ts`):
  - `declines.ts`: protocol_digest, worldgen_version, server_full, asset_pack_missing, content_unusable, content_mismatch.
  - `start_failures.ts`: key_unusable, no_memory, config_error, core_not_started, start_cache_unusable.
  - `client.ts`: flight (devtool label).
  - `base.luau`: joining, connecting, declined, failed, retry, quit, new_server, trust_advice, trust, leave, changed, offered, trusted, known_server, changed_advice, untrusted, trusting, forget_advice, forget, back, forgetting, forgotten, known_servers_unusable, known_servers_advice, cache_unusable, not_started, player_folder, start_result, devtools, tool_label, not_granted, kind_cannot.
  - Key names, viewpoint names, crosshair glyphs, control ids, tags, intents and stage names are bindings, identifiers or marks, not prose. The tool label template places the key beside its words; addresses, fingerprints, paths and result codes come from the view model.
- Criterion 3: before introducing placeholders, a one-off equality check against `f64cc147` compared the original 43 strings (including the composed Known server advice and trailing spaces) to the English table; identical. The corrected comment in `protocol.rs` changes the source digest per D-4Y4EBIKXBMFBDA77; no wire layout or shared data changed.
- Criteria 1–2: the three entry validators require content keys. `every_player_text_in_base_is_an_id_in_the_base_language` checks every entry and the script's lookups including unvisited screens, requiring each `words` argument in the compiled base table. `a_translation_is_one_paragraph_bounded_in_bytes_and_a_missing_one_shows_its_id` exercises a second language, bounds and a missing id. `test_base_mod` exercises a partial translation in Luau and a refused write to the table.

- Criteria 3–4: [sequential local check and suite](http://10.11.1.21:8765/_/s/c6abev57vm) passed, including the join and window UI scenarios, Luau analysis and Linux/ASan UI tests. No new server or scripted client.
- [Typed UI verification and CI for a40d36e1](http://10.11.1.21:8765/_/s/fzya5tf56c): the pinned analyzer accepts the base `words` path and rejects a literal toggle label, a control word as a button caption or intermediate title, numeric concatenation, a string helper and a malformed single window returned as a Screen. Existing rejects still fail on their intended fields. `mise run check` then `mise run test` passed (unmeasured), including `test_base_devtools` with a maximum-length missing id beside its key.

- [Template and guard verification, including branch-tip CI](http://10.11.1.21:8765/_/s/qggl6mxs7g): `mise run check` then `mise run test` passed (unmeasured). `the_shipped_script_keeps_the_display_type_boundary` mutates the complete base script for prose inside and outside `fill`, an `any` annotation, casts to `any`, `unknown` and `Text`, both weaker modes and an untyped or bypassed export. `test_base_mod` places translated text on both sides of the address and checks missing-id display. `test_base_devtools` retains the English labels.

- Merge d8248297: `mise run check` passed; `mise run test` failed only `the_view_model_declares_the_fields_and_types_pushed_by_the_client` (967 of 968 passed). Main's new checkout test expected plain strings for display values. CI 49033611098 was cancelled when superseded.
- [Merged verification on 1c139064](http://10.11.1.21:8765/_/s/5v2zrrnycw): `mise run check` then `mise run test` passed locally (unmeasured; 968 Rust tests passed, 11 skipped). [CI 49033958032](https://github.com/bvbahr/mork/actions/runs/49033958032) passed linux, windows and windows-run; each new player_text test reported 0.0 s at CI precision.

### Verdicts
1. Pass — decline, start-failure and tool entries require ids; Luau display types, reject fixtures and the shipped-script guard catch prose in base UI fields.
2. Pass — `every_player_text_in_base_is_an_id_in_the_base_language` resolves all entry and literal script ids in local English, even on unvisited screens; a second-language test verifies selection and missing ids.
3. Pass — the original wording comparison, join and window scenarios and Linux/ASan UI tests cover the English labels, failures and composed lines.
4. Pass — sequential local check and suite and all three CI jobs succeeded on 1c139064.
- On main at 25d29929 (text-ids merged): mise run check 25 s, mise run test 969 passed, 11 skipped.

## Harvest
- [x] decision (D-KXNRJ3JUHPPXMNEZ amended): `text.json` selects `language` from `languages`, each keyed by `<content pack>:<name>` (`mork.ui` for base). A missing translation displays its id, never another language. The UI script receives the selected table read-only as its top-level argument, so it needs no library, new global or generated code. Cues: `TextContent`, `MorkSettings::from_content`, `install_call`, `content/ui/types.luau`.
- [x] decision (D-JLEQJRMM4IFKIHHJ, structural; L-QFXQO7FVRYRW3G25 and L-QWDERIZ4T6W2FRMM corrected): Luau's `Text` brand separates display fields from ordinary strings: a control word can be prose in another position, which a vocabulary scan cannot tell. The host passes strings and the read-only pieces of templates split at `{}`. Only `words` for missing ids and `fill` for typed display values assert the brand. `Windows` excludes a tag so a malformed node cannot pass as a list. Rust checks literal lookup ids against English, not the words on screen. Cues: `content/ui/types.luau`, `content/ui/base.luau`, `client/tests/ui-rejects`, `check_script`.
- [x] decision (D-KTYO7L723HV5Z7X7): the source guard catches accidents in shipped UI, not adversarial scripts. It checks the trusted helpers and typed export to keep display prose translatable without imposing a source policy on player mods (D-KLDRXVXUNT5YLWRL). Cue: `check_script`.
- [x] learning (L-7AXGZLQWRJYLKZRV extended): the suite's build stamp like a deploy's refuses checkout edits mid-build (including a comment correction here); leave the checkout alone until the suite returns.
- perf: one local read at settings load, bounded copy and template split at VM init, base labels resolved once at script load. Composed lines look up the pre-split parts and join their display values when drawn. No performance claim or new measurement.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 inventoried and converted base text; kept settings and UI on one selection, separate from shared content.
- 2026-12-12 local check and unmeasured suite passed on the completed change.
- 2026-12-12 review: require literal lookups and delimited fields, size toggle labels for key and words, and key English entries with the registered UI pack id.
- 2026-12-12 re-review: lex Luau before checking direct literal text lookups; allow only the typed host vocabulary, the module path, join window id and key decoration outside them.
- 2026-12-12 corrected guard passed branch CI 49026040879.
- 2026-12-12 re-review: replaced the control vocabulary with typed display fields; kept literal id coverage separate. Local check and unmeasured suite passed.
- 2026-12-12 re-review: moved composition into translated templates and guarded the typed boundary, strict checking and export. Local check and unmeasured suite passed.
- 2026-12-12 Astra review history: initial review and re-reviews 1–3 said fix; re-review 4 said merge, both remaining musts resolved.
- 2026-12-12 merged origin/main at d05117ef (beam, cone test and checked sizes); kept both pack ids and cleared the borrowed translations pointer alongside the checked bytecode offset.
- 2026-12-12 taught the checkout test which C sources carry `Text`; it still distinguishes control keys and unions, and refuses unknown sources.
- 2026-12-12 verified all four criteria on 1c139064; local check and suite and CI 49033958032 passed. Harvest drafts handed to the lead.
- 2026-12-12 phase execute → finalize
