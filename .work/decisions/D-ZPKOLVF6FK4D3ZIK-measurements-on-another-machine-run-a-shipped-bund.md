---
status: accepted
date: 2026-12-04
read_if:
  - you measure or check anything on rob1 or another reference machine
  - you add a bench, shot or check that should run on the target
refs:
  - scripts/deploy.sh
  - scripts/bundle.sh
  - scripts/bundle-run.sh
  - scripts/play.sh
  - client/src/gpu.c#gpu_report
---

# D-ZPKOLVF6FK4D3ZIK Measurements on another machine run a shipped bundle on its real display

## Context
rob1 is the reference machine. Building there in place dragged the toolchain, the repo's history and a worktree per unit onto it, and every run waited on a build (B-WO2TYSL3V5FJNEGE, the owner's idea). Shots ran under xvfb, which renders in software.

## Decision
Runs on the target ship a bundle built here, laid out like a built checkout, with a provenance file naming the commit or the hash of uncommitted changes and the binaries' checksums; the deploy builds before it bundles. The target needs only a shell, its GPU driver and a few base tools, and keeps nothing after the run. Its host and anything its session would provide reach the run only through the host's own config. A windowed run draws on the target's real display, by the owner (2026-12-04); xvfb stays for hosts without one.

## Why
A measurement should time the machine, not its build, and say exactly which binaries it timed. A software-rendered frame says nothing about the GPU the budget is for. Keeping host names out of the repo keeps it publishable (B-6K6IQMTBLIKOY6JC).

## Consequences
New runs are added to bundle-run.sh's list. On rob1 the display is on the Intel iGPU, so a run meant for the Radeon needs DRI_PRIME=1 in its environment (L-DVZIEHVJRWR6FUZY). The client logs the GPU it draws on, and the stamp refuses a drawing run whose GPU is unknown.
