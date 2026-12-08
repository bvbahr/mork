---
status: accepted
date: 2026-12-04
read_if:
  - you change the headless EGL seam or its shutdown
  - you unload a GL or EGL library, or add a headless GL path
refs:
---

# D-CLC25LSXMEWM57O4 The UI client keeps libEGL loaded until exit

## Context
The UI spike took chunk-light's headless EGL seam, which unloads libEGL on close. Under the sanitizers that unload made ASan report the NVIDIA driver's memory as leaked and made TSan fail the run.

## Decision
The UI client releases its EGL context and display at close but never unloads the library.

## Why
A driver unloaded mid-process leaves its allocations unowned, so the sanitizers report its memory as ours, and a clean sanitizer run is the evidence the UI's hardening relies on. The process ends right after, so unloading saves nothing.

## Consequences
The real client has no EGL seam yet: it renders in a window, under Xvfb when headless. A seam added later keeps the library loaded too. The spike's seam is at commit e0bc44a.
