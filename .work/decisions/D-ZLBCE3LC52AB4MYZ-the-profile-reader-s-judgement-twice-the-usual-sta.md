---
status: accepted
date: 2026-12-11
read_if:
  - you change what the harness says stood out in a profile
  - you change the profile's columns or summaries
refs:
  - tools/harness/src/profile.rs#STANDS_OUT
  - tools/harness/src/profile.rs#Profile::read
---

# D-ZLBCE3LC52AB4MYZ The profile reader: twice the usual stands out, rows over their summary fail the read

## Context
`harness profile` reads a play profile and shows the frames that stood out (slice/perf-hud, U-GEEC7FCEUHFLLWEH). The writer is the core and the reader the harness, which links nothing of the workspace, so the two must agree by their own checks.

## Decision
A frame stands out when its interval, its main thread's CPU or its GPU's time is twice the profile's usual or more, the usual being the median over the frames that are whole and no capture's. The reader refuses rows that count more of a timing than its summary does, and knows which timings are the GPU's by the clock the profile's summaries name, to move them back by the trail (D-NCJSPMDO3C5R73WT).

## Why
At a steady refresh, twice the interval is a frame a refresh late, and the median moves little for the frames that stood out. Rows counting more than their summary mean the writer and reader disagree, which must fail rather than read. Taking the GPU's timings from the file's own clocks means the file says what to move back by the trail, not a list in the reader.

## Consequences
What stood out is relative to the profile's own frames, not a budget (D-57S2MQ6CN7OCSSDO); a writer that changes what a row counts must change the reader with it, and the suite's play step fails until both agree.
