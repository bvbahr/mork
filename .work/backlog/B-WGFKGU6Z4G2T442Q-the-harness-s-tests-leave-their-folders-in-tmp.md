---
created: 2026-12-23
---

# B-WGFKGU6Z4G2T442Q The harness's tests leave their folders in /tmp

## Why
Each run of the harness's tests leaves about eighty folders in the shared temp folder, named by the process id and
never removed. On 2026-12-23 gpc21's /tmp held 84,000 of them, 62,000 of agent1's, and had 80 % of its inodes used: at
100 % every program that writes there fails, for every user. A process id that comes round again meets a folder of the
other user's, which it cannot empty or write: `machine::tests::each_kind_of_power_reads_as_the_stamp_says` failed a
suite run on task/tiers-gates that way (PermissionDenied at machine.rs:327).

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- The sites are the uses of `std::env::temp_dir()` in tools/harness (src and tests), and tools/assets/src/cache.rs.
- One helper that makes a folder nobody else has and removes it when the test ends would close both.
- The folders already there still have to be cleared, each user's own.
