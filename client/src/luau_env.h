#ifndef MORK_CLIENT_LUAU_ENV_H
#define MORK_CLIENT_LUAU_ENV_H

#include "lua.h"
#include "luacode.h"
#include "lualib.h"

/* What a UI script may reach: nothing of Luau's libraries, which the screens so far do not need;
   every global the allowlist adds is one more thing to audit (B-OTZWME4ZA6AUNRJY). The one global
   is `require`, which answers an empty table, as scripts take only types from elsewhere and those
   only luau-analyze reads. The globals are frozen, so one frame cannot leave state in them for the
   next.

   Luau's compiler turns calls of its built-ins, such as math.floor, into fast calls that skip the
   environment unless it is marked unsafe. The environment is never marked safe, so every call is
   looked up in it, and a built-in the allowlist leaves out is nil. */

/* How UI scripts are compiled. */
const lua_CompileOptions *luau_env_compile_options(void);

/* Sets the globals of a fresh VM; `extra`, ending in an entry with no name, adds more, for the
   tests' own; nullptr for none. */
void luau_env_install(lua_State *L, const luaL_Reg *extra);

#endif
