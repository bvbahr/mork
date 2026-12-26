---
date: 2026-12-15
read_if:
  - scripting key presses in a window UI scenario
  - a scripted shot shows a control already changed
refs:
  - client/src/ui_window.c#KEY_SETTLE_FRAMES
---

# L-ZOUWXX64CTXKEWKL A scripted key acts in its own frame; what comes late is the client's answer, so a step waits on the list built past it

## Observation
- Dear ImGui acts on a navigation key in the frame it is given: a checkbox shot in that frame is already flipped before the client has answered. A scripted key now goes down after its frame is laid out, so the shot shows the screen it is pressed on.
- A key such as the devtools key changes the client's model at once, so a scripted step waits for a draw list built past the model it was pressed on, recorded at the press. A step that asked the client for nothing (Down onto the first tool) may change nothing visible, so its successor waits a few frames at most (`KEY_SETTLE_FRAMES`); a step that asked waits for the answer.
- A step that asked for something and changed nothing, such as picking the choice already picked, gets no new list, so the step after it hangs until the run's guard ends it. A scenario presses only what changes.

## Why it matters
L-NAOHFXKG7EB6FDVD's three frames are for injected clicks; a key is taken in its own frame, and what is late is the client's answer and the list built from it. A scripted step waits on that list, not on a frame count.
