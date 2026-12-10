---
created: 2026-12-10
---

# B-DFD5E7ISSGPXTMQH Night's allocation test waits for a relight per transition instead of counting publications against server ticks

## Why
Night's allocation test (`server/tests/night.rs#a_watchers_frames_allocate_nothing_while_a_carrier_walks_across_a_load_and_a_release`) walks the carrier four times for eight live server ticks each and then requires at least four more light publications. How many relights complete in that time depends on the scheduler: a worker's job can be slow, and changes coalesce while a job is outstanding, so correct zero-allocation code can fail because the server's clock ran ahead of the watcher and its workers (review 31, finding 4). That is a throughput bound inside a correctness assertion.

## Notes
- The test should observe one completed relight per movement or load transition, its frames pumped under the allocation counter until the publication for that transition is seen, and keep only a hang guard (`FRAMES_WITHIN`) around that progress; publication rates and latency belong to the measured scenario.
- slice/test-shape (U-ZNOMEY6DKQTPHO2G) is reworking such wall-clock bounds out of the suite: take this up with it, or after it to its shape.
