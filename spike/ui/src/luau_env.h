#ifndef LUAU_ENV_H
#define LUAU_ENV_H

#include "lua.h"

// The environment UI scripts see: an allowlist of Luau's libraries copied into a table that is the
// state's globals, frozen, so nothing else is reachable by name and a script cannot add a global.
// Left off on purpose:
// - pcall, xpcall and coroutines: the watchdog stops a script by raising an error from the
//   interrupt callback, which a script's own pcall would catch and run on;
// - the patterns of string.match, gmatch and gsub, which run long in C where no interrupt lands;
//   string.find stays, but finds the plain text only, so the analyzer's idea of it holds;
// - metatables, so that no script code runs when the client reads a value; the files, the OS,
//   loading code, debug, buffers, utf8 and vectors, which a UI has no use for.
//
// Call once on a new state, before anything is loaded into it.
void luau_env_install(lua_State *L);

#endif
