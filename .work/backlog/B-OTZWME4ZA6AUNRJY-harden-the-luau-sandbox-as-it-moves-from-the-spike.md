---
created: 2026-12-04
---

# B-OTZWME4ZA6AUNRJY Harden the Luau sandbox as it moves from the spike into the client

## Why
The probe's sandbox passed two Opus reviews as spike reference, but each review left items that only matter once Luau runs in the real client: a check that passes when its own list is wrong, a test switch read at run time, and one allocation outside protection. Applies if the owner chooses Luau (/opt/coding/share/mork/drive-calls/2026-12-04-ui-language.ask.json).

## Notes
- builtins.sh takes its names from the list it checks, so dropping a name from luau_disabled_builtins.inc reopens the fast-call bypass and the test still passes; take the names from Luau's Compiler/src/Builtins.cpp minus the allowlist.
- On a load error, error_text pushes a C function outside protection; with the pool nearly full that can still abort the client. Format the error inside the protected load.
- MORK_UI_TEST_UNGUARDED_LIBRARY is a getenv in the sandbox setup; make it a compile-time test define or a test-only hanging built-in.
- Per-category memory limits (lua_setmemcat) were not tried; the pool is the cap today.
- SHOT_DIR in spike/ui/mise.toml still names the Janet build folder for Luau shots.
