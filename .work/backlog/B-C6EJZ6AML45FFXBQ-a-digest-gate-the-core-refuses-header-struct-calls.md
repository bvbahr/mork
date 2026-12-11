---
needs: owner
created: 2026-12-09
---

# B-C6EJZ6AML45FFXBQ A digest gate: the core refuses header-struct calls until the digest was agreed

## Why
The digest's second check (MorkConfig::api_digest) covers only footprint and init, so a client that skips `mork_core_check_digest` still fails open at load_settings, load_ui and mork_position_* (content_footprint takes a core handle, so only init reaches it). A gate would make the first check the only one, and binding.

## Notes
- Shape: the core remembers in one process-wide atomic that the digest was agreed and refuses every call that takes or fills a header struct until it was; MorkConfig loses api_digest. The gate lives in ffi.rs, so Rust tests that call state:: directly are unaffected; the c_api.rs helpers call the check once; the refusal test goes in a test binary of its own (it needs a process where nothing agreed yet). Cost: the atomic, and rewording D-MCHY5XMDLE43RFHO and D-WAITJHUJJGGWCIPM.
- Owner's call, asked again on drive-calls/2026-12-11-open-calls (dert shelf), question digest-gate; gate-now recommended. The first sheet was withdrawn as stale. From task/digest-first (U-LFPRWWSALH4KQ3K6).
