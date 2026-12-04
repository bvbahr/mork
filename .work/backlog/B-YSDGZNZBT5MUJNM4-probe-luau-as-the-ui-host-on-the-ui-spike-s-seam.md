---
created: 2026-12-04
---

# B-YSDGZNZBT5MUJNM4 Probe: Luau as the UI host on the UI spike's seam

## Why
The UI host language is Janet provisionally (D-LA45IPBMOXEW5VSL). The owner will not write UI code; modders and LLMs will, which favours a typed, widely known language, and Janet's hardest host work is specific to it (L-7GLUWSJLDEN4EJDI). Luau's advantages are from its documentation only.

## Notes
A slice beside shared-world's early waves, decided before any real screen. Swap only the host layer of spike/ui (view model, intents, tree, draw list, checks and bench carry over) and port the inventory script. Recast the adversarial cases for Luau (runaway loops, deep and shared trees, memory pressure, long built-ins), measure script frame and GC on rob1 against Janet's 0.96/1.19 ms, and try typing the view model and intents for mod authors. Luau needs a C++ toolchain, which Dear ImGui already brings. Outcome: a decision that supersedes or confirms Janet.
