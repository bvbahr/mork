---
created: 2026-12-21
---

# B-Y7L5E74JZGJ66FLW Adapt the input lead to the link

## Why
The lead comes from the round trip alone, so on a link that loses packets upstream inputs come late and the own walk is corrected. Four more ticks nearly end that, but cost every player that delay. The owner chose to try a lead that adapts (drive-calls/2026-12-16-lead-rule, `adaptive`), and on 2026-12-21 judged their walk acceptable on the impaired link as it is, so this is an improvement, not a repair.

## Done-when
- the server tells how early or late inputs arrive, and the client raises or lowers its extra lead gradually within limits
- on steady, lossy, changing and bandwidth-limited links, corrections fall as with the fixed margin, and a clean link pays nothing
- today's default stays until then; after it, D-3DHMLFXBHQKGS7FD names the rule, and `input_lead_margin_ticks` and the set `horde-lead-trial` become its knob or go

## Notes
- Measure with a walk that turns on every input; the predicted-walk route turns only between legs and shows no fold corrections (L-TM5M76X5BZ65WDGS).
- A limited downlink makes the heard clock stale, and late inputs then rise several times under Cubic and less under BBR.
- If the lead is not enough or its delay is unwelcome: redundant input datagrams, which reopen D-NQZOY45L24TQMRQ7 and D-Y44D3GMEBBFV7MLS.
- On a clean link the first inputs of a visit wait a tick or two between being queued and written while the world loads; look there first if early inputs matter.
- B-2SFODPHMAM4DUM7V likely has the same cause.
