# Overarching review 15 (2026-12-09)

Range: 89b11b8..0b2ced5 (review 14's commit to main, through pump-cpu and bundle-runs). Reviewer: openai-codex/gpt-6.2-astra through pi; each finding verified by Fable against the tree.

| # | Finding | Verdict | Which side was wrong | Disposition |
|---|---|---|---|---|
| 1 | prune-builds reads a path it cannot look up as absent, so --remove can remove a live checkout's output | confirmed; low on rob1 (every checkout is the same user's) | the code, against D-KMHXC6H3SEWTS7QP | backlog B-COWKOPXJINU4EH3R, before any unattended --remove; the prune-builds sheet's context corrected |
| 2 | A bundle ships the compiled folders of deleted content sets (main's output holds small-view and far-view) | confirmed | the code: mork-content never clears what it did not compile | backlog B-EPGFUEZJCQ5XPF3N |
| 3 | D-ZPKO says deploy holds the target's lock exclusively for the run; the run takes it itself | confirmed | the record | D-ZPKOLVF6FK4D3ZIK's lock sentence |
| 4 | D-NBON's clock rule carries the tick, worker jobs and every timing label, and it has no rank | confirmed | the rank | owner's sheet |
| 5 | B-TTBU still asks to prune the folders of gone checkouts | confirmed | the backlog | B-TTBUOXWQ435L7A4S's Why and Notes |
| 6 | A replica test says workers time their jobs on the core's clock | confirmed | the comment | core/src/replica.rs |

Owner call: drive-calls/2026-12-09-overarching-15.ask.json.
