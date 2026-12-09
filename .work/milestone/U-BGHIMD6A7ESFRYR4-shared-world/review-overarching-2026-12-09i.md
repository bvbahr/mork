# Overarching review 14 (2026-12-09), covering review 15's range

Range: 716cdd2..de826c8 (review 13's commit to main, through deploy-lock). The first run stalled for an hour with no output and was stopped; the second covered review 15's merges too, so this report stands for both. Reviewer: openai-codex/gpt-6.2-astra through pi; each finding verified by Fable against the tree.

| # | Finding | Verdict | Which side was wrong | Disposition |
|---|---|---|---|---|
| 1 | A measured run can start after the quiet wait's deadline | rejected as a defect: the bound limits blocking; a look begun in time is finished, at most two samples past it, and a longest wait of 0 means "look once" | the record was loose | D-4DCUEZRCVRYPM5K4: the bound's sentence says a look begun within it is finished |
| 2 | D-I3IQ and B-AHDL group ui-screen with bench and shot as not judged on load during the run, but ui-screen.sh calls frames_verdict | confirmed | the records | D-I3IQ65MTM54VNXKW's consequence; B-AHDLGENGYCIIONZC's Why and Notes |
| 3 | suite-stamp's constraints still say the suite takes no lock and is wrapped in flock -x, which test.sh refuses | confirmed; the one-sentence fix was too coarse | the unit's doc | U-2RO7LTGYAKJ2YYUK's lock and wait bullets rewritten in place; Evidence and Log kept as history |
| 4 | dolls.rs and blocks.rs hand-check their entry counts, against D-P47M's between | confirmed | the code (shape, not acceptance) | backlog B-HKCIQEOLQKY2NMD5 |
| 5 | Comments and records say the client draws pages; it draws runs of live pages | partly: replica.rs already said runs; D-ZS43 is not superseded; the learning's title keeps its insight | two comments, one decision clause, one learning sentence | core/src/pages.rs, capi/src/state.rs, D-ZS43UVPNS5JBWJAV, L-GD2FKL5WRNUN7H5R |
| 6 | D-GFA2WEPZTFD5MWA7 now carries several units' contracts and has no rank | confirmed in substance | the rank | owner's sheet, with the question of who applies such re-ranks |

Owner calls: drive-calls/2026-12-09-overarching-14.ask.json.
