---
date: 2026-12-11
read_if:
  - capturing frames of a windowed client run
refs:
  - tools/harness/src/window.rs#WindowClient::start
---

# L-7JCOVNHRXLVOQIBP Windowed frames under Xvfb: xwd by the window's title, never kept raw

## Observation
Frames of a windowed run can be taken under Xvfb with `xwd -name mork` (the client titles its window mork) and converted as taken. A raw dump is about 3.7 MB a frame.

## Why it matters
Raw dumps fill a disk fast, and /tmp is a tmpfs; convert each frame as it is taken and keep only the converted one, outside /tmp.
