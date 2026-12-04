#ifndef LUAU_ENV_H
#define LUAU_ENV_H

#include "lua.h"
#include "luacode.h"

// The environment UI scripts see: an allowlist of Luau's libraries copied into a table that is the
// state's globals, frozen, so nothing else is reachable by name and a script cannot add a global.
// Left off on purpose:
// - pcall, xpcall and coroutines: the watchdog stops a script by raising an error from the
//   interrupt callback, which a script's own pcall would catch and run on;
// - metatables, so that no script code runs when the client reads a value; the files, the OS,
//   loading code, debug, buffers, utf8 and vectors, which a UI has no use for.
// `require` is there only so that a script can import its types, and gives back an empty table.
// Luau's pattern matcher and table.sort poll the interrupt as they work (sort through a wrapper),
// so they stay.
//
// Call once on a new state, before anything is loaded into it.
void luau_env_install(lua_State *L);

// What a script is compiled with. The compiler turns calls of some built-ins into fast calls that
// skip the environment, so those that the environment leaves out are compiled out too.
lua_CompileOptions *luau_env_compile_options(void);

#endif
