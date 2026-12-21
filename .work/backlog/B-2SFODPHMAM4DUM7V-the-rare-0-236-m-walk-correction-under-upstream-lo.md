---
created: 2026-12-15
---

# B-2SFODPHMAM4DUM7V Make the rare 0.236 m walk correction under upstream loss go

## Why
When 2 % upstream loss meets a key change (rtt-100), the predicted walk is corrected by about 0.236 m, rarely. The owner accepted it as is for now and may want it improved later, so it stays a candidate, never urgent. Found by overarching review 57, finding 1 (review-overarching-2026-12-15b.md); predict-walk (U-Z6CGNDOIBQFD2UYB) closed with it.

## Done-when
- at rtt-100 with 2 % upstream loss, a key change brings no visible correction

## Notes
owner (review57 sheet, 2026-12-15): accept; "we might look into improving it later".
- Likely the same cause as B-Y7L5E74JZGJ66FLW (inputs held behind a lost packet, folded late). Keep it open until the key-change case itself shows no visible correction under its own impairment, key changes at full pace included.
