---
date: 2026-12-04
read_if:
  - you add a callback or event to UI trees
  - you design the UI script API
refs:
  - client/src/ui_tree.c
---

# L-BGNERF3LDCTI7GLK A tree carries a function only where the host calls it inside the budgeted frame

## Observation
The inventory needed a script's judgement while a drag hovers (can this land here, and what would it do). Making :on-drop a function in the tree, called by the host inside the script's own budgeted frame, gave that without letting the script run outside its budget or keep state the host cannot see; every other node stays plain data.

## Why it matters
It is the pattern for any future callback: called by the host, inside the budget, returning data. The client's tree has no callback yet; the spike's, which still has it, is at commit e0bc44a.
