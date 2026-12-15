---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you measure or check anything on the reference machine
  - you add a bench, shot or check that should run on the target
refs:
  - scripts/budget.sh#budget_run_tell
  - tools/harness/src/runs.rs
  - tools/harness/src/verdict.rs#run_tell
  - scripts/deploy.sh
  - scripts/bundle.sh
  - scripts/bundle-run.sh
  - tools/harness/src/run/visit_run.rs#SHOT
  - client/src/gpu.c#gpu_report
---

# D-ZPKOLVF6FK4D3ZIK Measurements on another machine run a shipped bundle on its real display

## Context
rob1 was the reference machine. Building there in place dragged the toolchain, the repo's history and a worktree per unit onto it, and every run waited on a build (the owner's idea). Shots ran under xvfb, which renders in software.

## Decision
Runs on the target ship a bundle built here, laid out like a built checkout, with a provenance file naming the commit or the hash of uncommitted changes and the binaries' checksums; the deploy builds before it bundles. The target needs only a shell, its GPU driver and a few base tools, and keeps nothing after the run. Its host and anything its session would provide reach the run only through the host's own config. A windowed run draws on the target's real display, by the owner (2026-12-04); xvfb stays for hosts without one.

## Why
A measurement should time the machine, not its build, and say exactly which binaries it timed. A software-rendered frame says nothing about the GPU the budget is for. Keeping host names out of the repo keeps it publishable (B-6K6IQMTBLIKOY6JC).

## Consequences
New runs are added to the harness's run table (tools/harness/src/runs.rs) and bundle-run.sh's dispatch. What the target's own session would provide, a display or a GPU's selection, reaches the run through MORK_DEPLOY_ENV. Deploy holds the target's measurement lock (MORK_DEPLOY_LOCK) shared for shipping, fetching and removing; the run takes it exclusively itself (scripts/bundle-run.sh), a measurement after it waited without the lock for a quiet target, a run that measures nothing without the wait. Whether the run measures is the target's answer, written into its logs (budget.sh#budget_run_tell) and read by deploy, which holds the logs to a complete stamp unless the answer says the run measures nothing. The client logs the GPU it draws on, and the stamp refuses a drawing run whose GPU is unknown.
