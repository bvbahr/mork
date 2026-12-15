---
date: 2026-12-15
read_if:
  - reading or writing the prediction's correction counts or a synthetic trace
refs:
  - core/src/predict.rs#MorkPredictionCounts
---

# L-PLBKUUZVLSJPNFSL A constant offset between the server's words and a replay is one correction, not one per word

## Observation
In a synthetic trace whose server words were all off by the same small offset, the prediction counted one correction, not one per word: the replay goes on from the word it was told, so after the first word it agrees again.

## Why it matters
The correction rate counts disagreements that grow, not a standing offset. A synthetic trace says which kind it holds, and its expected counts follow from that.
