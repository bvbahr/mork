#include "luau_env.h"

static const lua_CompileOptions COMPILE_OPTIONS = {
    .optimizationLevel = 1,
    /* Line numbers, for the errors a script's author reads. */
    .debugLevel = 1,
};

const lua_CompileOptions *luau_env_compile_options(void)
{
    return &COMPILE_OPTIONS;
}

static int require_types_only(lua_State *L)
{
    lua_newtable(L);
    return 1;
}

void luau_env_install(lua_State *L, const luaL_Reg *extra)
{
    lua_pushcfunction(L, require_types_only, "require");
    lua_setglobal(L, "require");
    for (const luaL_Reg *entry = extra; entry != nullptr && entry->name != nullptr; entry++) {
        lua_pushcfunction(L, entry->func, entry->name);
        lua_setglobal(L, entry->name);
    }
    lua_setreadonly(L, LUA_GLOBALSINDEX, 1);
}
