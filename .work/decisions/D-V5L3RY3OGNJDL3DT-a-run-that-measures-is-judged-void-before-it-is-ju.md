---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you measure frame, tick or memory costs
  - you change how a run waits for a quiet host or is judged void
  - you add a run to bundle-run.sh or deploy one to the reference machine
refs:
  - scripts/budget.sh#budget_run_measures
  - scripts/budget.sh#budget_run_verdict
  - tools/harness/src/verdict.rs#run_verdict
  - tools/harness/src/verdict.rs#composited
  - tools/harness/src/verdict.rs#logs_hold
  - scripts/env.sh#display_needed
  - tools/harness/src/run/common.rs#report_err
  - tools/harness/src/server.rs#Server::start
  - tools/harness/src/window.rs#WindowClient::start
  - tools/harness/src/runs.rs
  - tools/harness/src/stamp.rs
  - tools/harness/src/run/gate.rs
  - tools/harness/src/run/common.rs#Failure
---

# D-V5L3RY3OGNJDL3DT A run that measures is judged void before it is judged failed, through one gate

## Context
A measurement taken on a loaded, throttled or composited host measures the host, and a run whose client then fails reads as a failed workload though nothing of the game was measured. This contract was stated in D-I3IQ65MTM54VNXKW's consequences (dig it), which the host move deleted on 2026-12-10 with the machine it named; D-RU5OXNOXJ2EKDEIZ names the machines but not the gate, so it is stated here on its own, apart from which machine measures.

## Decision
Every run that measures (budget_run_measures / tools/harness/src/runs.rs: one of the harness's measurements, not drawn in software) waits for a quiet host and passes one verdict before anything else can fail it: void (exit 3, run it again) on load past TEST_OTHERS_PERCENT, a stamp that does not hold, a window that was short, never opened or closed with the view not whole, and, on a run that holds the measurement lock exclusively, a governor other than performance (the owner, 2026-12-23; powersave until then, D-4DCUEZRCVRYPM5K4) or a compositor on the display it drew on, and, on a locked measurement of the reference machine, a start at another firmware profile than performance or without AC positively reported. A run that measures nothing (evidence runs, software-drawn runs) is stamped and neither waited for nor judged; a drawn run whose client drew in software is refused (exit 2) first.

## Why
Void before failed keeps a host's noise from reading as the game's regression, which judging failures first would not. One gate, not a check per script, keeps the frame runs, ui-screen, world, the measured scenarios and the shot from drifting apart. The governor and compositor rules apply only under the exclusive lock since harness-step1 (a6870c67, 2026-12-09): a run that does not hold it is not a judged measurement on the reference machine, so its display and governor are the developer's own; this narrows D-I3IQ65MTM54VNXKW's wording, which voided any drawn measuring run on a composited display, and is kept on purpose. The reference machine's power is judged because a profile or supply change moves every cost the budgets judge: the owner chose performance on AC (2026-12-13, task/power-rule U-Q4HJUFHVI5HIB7DK), and the budgets were re-established there (anchor 20261214T205359Z-scenarios). The suite's measuring host is a desktop with neither, so the rule is the reference machine's only.

## Consequences
A new measured run joins the harness's run table (tools/harness/src/runs.rs) and inherits the gate; a script that judges a measurement by its own exit is refused review. Deploy holds a run's logs to a complete stamp unless the target says the run measures nothing (logs_hold). Nothing ends a stamped script between its stamp's begin and end: a server, player or window that fails to start returns its failure to the verdict, and a run whose client never ran is stamped as drawing nothing, so a start that fails on a loaded host is void, not failed (task/gate-startup). A run's body keeps what it would say of its failure (a seat that left, a client over its guard) and tells it only after the verdict, and not at all when the run is void: what failed in a run the machine spoiled is not news of the game (task/harness-frame-measured). Another required profile, judging power on the suite's host, or voiding unlocked composited runs would be a change to this decision.
