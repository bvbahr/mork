// memmem.
#define _GNU_SOURCE

#include "luau_env.h"

#include <string.h>

#include "lualib.h"

// What of the base library a script gets.
static const char *const base_functions[] = {
    "assert", "error", "ipairs", "pairs", "next", "select", "tonumber", "tostring", "type", "typeof", "rawequal",
    "rawlen", "rawget",
};

// What of string a script gets besides its find: the patterns are off.
static const char *const string_functions[] = {"len", "sub", "upper", "lower", "rep", "byte", "char", "format", "reverse"};

// Whole libraries that are pure functions over a script's own data.
static const char *const pure_libraries[] = {"math", "table", "bit32"};

// string.find as the language types it, but always for the plain text: a pattern can backtrack for
// as long as it likes in one C call, which no interrupt lands in.
static int string_find_plain(lua_State *L) {
    size_t length, needle_length;
    const char *text = luaL_checklstring(L, 1, &length);
    const char *needle = luaL_checklstring(L, 2, &needle_length);
    int init = luaL_optinteger(L, 3, 1);
    // From the start, or counted from the end when negative.
    size_t from = init > 0 ? (size_t)init - 1 : (init == 0 || (size_t)-init > length) ? 0 : length - (size_t)-init;
    if (from > length) {
        lua_pushnil(L);
        return 1;
    }
    const char *found = memmem(text + from, length - from, needle, needle_length);
    if (!found) {
        lua_pushnil(L);
        return 1;
    }
    lua_pushinteger(L, (int)(found - text) + 1);
    lua_pushinteger(L, (int)(found - text + needle_length));
    return 2;
}

// Copies the field `name` of the table at `from` into the one on top.
static void copy_field(lua_State *L, int from, const char *name) {
    lua_getfield(L, from, name);
    lua_setfield(L, -2, name);
}

// Pushes a frozen table holding `names` of the library `library`, or all its fields when NULL.
static void push_library(lua_State *L, const char *library, const char *const *names, size_t count) {
    lua_getglobal(L, library);
    int source = lua_gettop(L);
    lua_newtable(L);
    if (names) {
        for (size_t i = 0; i < count; i++) copy_field(L, source, names[i]);
    } else {
        lua_pushnil(L);
        while (lua_next(L, source)) {
            lua_pushvalue(L, -2);
            lua_insert(L, -2);
            lua_settable(L, -4);
        }
    }
    lua_remove(L, source);
}

void luau_env_install(lua_State *L) {
    luaL_openlibs(L);

    lua_newtable(L);
    int env = lua_gettop(L);
    for (size_t i = 0; i < sizeof base_functions / sizeof base_functions[0]; i++) {
        lua_getglobal(L, base_functions[i]);
        lua_setfield(L, env, base_functions[i]);
    }
    for (size_t i = 0; i < sizeof pure_libraries / sizeof pure_libraries[0]; i++) {
        push_library(L, pure_libraries[i], NULL, 0);
        lua_setreadonly(L, -1, 1);
        lua_setfield(L, env, pure_libraries[i]);
    }
    push_library(L, "string", string_functions, sizeof string_functions / sizeof string_functions[0]);
    lua_pushcfunction(L, string_find_plain, "find");
    lua_setfield(L, -2, "find");
    lua_setreadonly(L, -1, 1);

    // "text":upper() reaches string through the strings' metatable, which holds the whole library.
    lua_pushliteral(L, "");
    lua_getmetatable(L, -1);
    lua_pushvalue(L, -3);
    lua_setfield(L, -2, "__index");
    lua_setreadonly(L, -1, 1);
    lua_pop(L, 2);

    lua_setfield(L, env, "string");
    lua_pushvalue(L, env);
    lua_replace(L, LUA_GLOBALSINDEX);
    lua_settop(L, 0);
    lua_setreadonly(L, LUA_GLOBALSINDEX, 1);
    lua_setsafeenv(L, LUA_GLOBALSINDEX, 1);
}
