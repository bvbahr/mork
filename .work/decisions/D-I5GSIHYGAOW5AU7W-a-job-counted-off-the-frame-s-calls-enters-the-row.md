---
status: accepted
date: 2026-12-11
read_if:
  - you change how a histogram records or is read across threads
  - you add a timing recorded off the main thread
refs:
  - core/src/metrics.rs#Histogram::totals
  - core/src/metrics.rs#Histogram::record
  - capi/src/timings.rs#Timings::begin_frame
---

# D-I5GSIHYGAOW5AU7W A job counted off the frame's calls enters the row of the frame it finished in, by its histogram's running totals

## Context
Some timings are counted off the frame's own calls: the worker threads' jobs, recorded on their threads while the frame runs, and how soon an edit shows, which the replica counts into a histogram it holds (slice/perf-hud, U-GEEC7FCEUHFLLWEH).

## Decision
Such a timing enters the frame's row as its histogram's running totals' growth between two frame boundaries, so a job lands in the row of the frame it finished in. A histogram keeps its count beside its buckets for this; the count is a duration's last write, released, and the totals read the count first, acquiring, so a boundary that waits for the count to grow takes every duration's micros with it or before it.

## Why
These timings are recorded where the frame's calls do not pass, so the boundary reads what their histograms counted rather than each record reaching the row. Reading totals is two loads, where summing a histogram's buckets at every boundary is work the frame pays for. The ordering is for the workers, which record while the boundary reads: read the other way round, a boundary could take a job's count without its micros and a row would undercount the frame.

## Consequences
A row may hold a job's micros a frame before its count; a reader must not assert that a row's sum divides by its count.
