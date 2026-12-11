---
created: 2026-12-04
---

# B-3FGUTOQCAHMLI2S6 Why composing costs three times more in the client than in the bench

## Why
On rob1, composing 300 actors takes 0.73 ms p50 in the bench but 2.4 ms in the client's pump, on the same CPU. Something in the client (cache pressure, the GPU driver's thread, the timing scope) triples the cost.

## Notes
perf. Profile the client's pump on the reference machine before optimising the composer itself; then consider composing across workers and reduced-rate posing for distant actors.
- The client's 2.4 ms was wall time; since task/pump-cpu `timing actors-pump` is the API thread's CPU: re-measure it against the bench first.
- task/pump-live (U-5XCJ4OY5DCMUYVKA) measured the pump's walk over every slot at about 2 us of a pump at 1024 slots on the build host and left it, as the client's table is sized to its crowd: actors-pump's 3.3 to 4.9 ms worst frames at 192 to 256 actors on the reference machine are not the walk. Re-read them on thread CPU when this item is taken up, against the bench's composing figure.
