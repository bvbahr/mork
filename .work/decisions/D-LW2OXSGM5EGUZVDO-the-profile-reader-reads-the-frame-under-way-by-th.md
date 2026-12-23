---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - you change how the harness reads a profile's last row
  - you change when the client writes a profile
refs:
  - tools/harness/src/profile.rs#Cause
  - capi/src/profile.rs#MorkProfileCause
---

# D-LW2OXSGM5EGUZVDO The profile reader reads the frame under way by the profile's cause

## Context
A profile's last row is the frame under way when it was written, marked the capture's by the writer, and what that row holds depends on why the profile was written (slice/perf-hud, U-GEEC7FCEUHFLLWEH).

## Decision
The harness's reader reads the frame under way by the profile's cause. A quit's profile is written after its last frame, so that row is the game's frame though marked the capture's, eligible to stand out, and cut short, with none of the GPU's times, when it counted no `frame`, the quit a failure's. A key's profile is written as the frame begins, so its row is the capture's stall, passed over, and holds none of the GPU's times; the frames whose times would have arrived in it are said not arrived. A rejoin's profile, written when a session ends for a farther view, is read as a key's.

A profile covers a session, not a setting: it names the settings in use when it was written, and its rows and summaries may hold frames drawn at others.

## Why
One reading of the last row would either drop a quit's real last frame or count a key's stall as play. A GPU time that never arrived is said so, not read as zero.

## Consequences
A new cause of writing a profile must say where its frame under way stands, and a cause the reader does not know fails the read. A key pressed in a play run's last frame marks the same row the quit does, so its stall is read as the game's: the writer does not tell the two apart, which is accepted as rare. A key in a scripted run's last frame writes nothing, as a scripted run writes no profile, but for the window UI scenario, which asks for its rejoin's and its quit's.
