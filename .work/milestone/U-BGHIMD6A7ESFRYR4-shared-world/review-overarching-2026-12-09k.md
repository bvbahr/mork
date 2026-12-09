# Overarching review 16 (2026-12-09)

Range: 0b2ced5..56d7a53 (review 15 and its fixes, wine-quiet, evidence-runs, schema-identity, count-between). Reviewer: openai-codex/gpt-6.2-astra through pi; each finding verified by Fable against the tree.

| # | Finding | Verdict | Which side was wrong | Disposition |
|---|---|---|---|---|
| 1 | deploy fails a software frame run that passed, on a stamp the machine refused, as it checks by name, not by whether the run measured | confirmed; narrow (software runs do not go through deploy today) | deploy.sh, against D-I3IQ65MTM54VNXKW | backlog B-G6JAVPO2P37ETLD6 |
| 2 | the structural-coverage test reads the checkout through the compile-time path | confirmed; also two content tests the record had missed | the test and B-Y4FB's scope | B-Y4FBBL5DY2JOV4WV's "What is left" lists all four |
| 3 | world.sh waits and judges on its own say, not budget_run_measures' | confirmed; latent (they agree today) | world.sh | backlog B-4CGACVPFSUQR2DTH |
| 4 | the limits slice presents delivered instruments as gaps; its STATE says every frame run is void-judged | confirmed; the reviewer's replacement dropped the design's premise | the slice's docs | DESIGN.md's gap list in the past, each gap's closing named; STATE.md's line |

No owner call.
