---
created: 2026-12-15
---

# B-VKPMZH3YWCLRP3RH MorkFlight validates itself as D-P47MGYQK4IQPVQZO says, its caller naming the part

## Why
D-P47MGYQK4IQPVQZO: a content struct checks itself with `validate(&self)`, its message naming only its own fields, and the caller adds the prefix. `core/src/content/habitus.rs#MorkFlight` takes the part's name as an argument instead (`validate(&self, part)`), so that its two parts, `flight` and `fly_through`, word their messages apart (task/devtools-noclip, U-ORDM2HGJFZNFVCKL; before it, the messages hard-coded `flight.`). One shape for one thing; a reader of the record finds a second here.

## Done-when
- `MorkFlight` checks itself with `validate(&self)`, its messages naming `speed`, `climb_speed`, `acceleration`, `able`; `MorkHabitus::validate` prefixes them with `flight.` or `fly_through.`, and the habitus tests' messages are unchanged

## Notes
- Small, local, no wire or digest change: the messages are content's load errors.
