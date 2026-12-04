// memmem.
#define _GNU_SOURCE

#include "luau_env.h"

#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include "lualib.h"

// What of the base library a script gets.
static const char *const base_functions[] = {
    "assert", "error", "ipairs", "pairs", "next", "select", "tonumber", "tostring", "type", "typeof", "rawequal",
    "rawlen", "rawget",
};

// What of string a script gets, the patterns included: Luau's matcher calls the interrupt at every
// step, so a pattern that backtracks without end is stopped like a loop.
static const char *const string_functions[] = {"len",  "sub",  "upper", "lower", "rep",   "byte",
                                               "char", "find", "match", "gmatch", "gsub", "format",
                                               "reverse"};

// Whole libraries that are pure functions over a script's own data. table.sort is replaced.
static const char *const pure_libraries[] = {"math", "table", "bit32"};

// Built-ins that are off, though the compiler makes fast calls of them (see the file).
static const char *const disabled_builtins[] = {
#include "luau_disabled_builtins.inc"
    NULL,
};

static lua_CompileOptions compile_options = {
    .optimizationLevel = 1,
    .debugLevel = 1,
    .disabledBuiltins = disabled_builtins,
};

lua_CompileOptions *luau_env_compile_options(void) {
    return &compile_options;
}

// Where a long C loop of the libraries lets the watchdog in: the interrupt callback, called as the
// VM calls it, which raises the script's error when the watchdog has asked.
static void poll_interrupt(lua_State *L) {
    void (*interrupt)(lua_State *, int) = lua_callbacks(L)->interrupt;
    if (interrupt) interrupt(L, -1);
}

// The comparison of table.sort when the script gives none. Sort compares in C, and each comparison
// of long strings can be long, so it asks the watchdog between comparisons.
static int less_polled(lua_State *L) {
    poll_interrupt(L);
    lua_pushboolean(L, lua_lessthan(L, 1, 2));
    return 1;
}

// table.sort, with a comparison that polls the interrupt when the script has none; with one of its
// own, Luau's VM calls the interrupt for that.
static int sort_polled(lua_State *L) {
    luaL_checktype(L, 1, LUA_TTABLE);
    bool has_less = !lua_isnoneornil(L, 2);
    lua_pushvalue(L, lua_upvalueindex(1));
    lua_pushvalue(L, 1);
    if (has_less) {
        lua_pushvalue(L, 2);
    } else {
        lua_pushcfunction(L, less_polled, "less");
    }
    lua_call(L, 2, 0);
    return 0;
}

// `require`, for the one thing scripts take from elsewhere: their types (ui/types.luau), which only
// luau-analyze reads. Loading code is not on offer, so this gives back an empty table, whatever the
// name.
static int require_types_only(lua_State *L) {
    lua_newtable(L);
    return 1;
}

// Whether `pattern` holds a character that makes it more than text.
static bool has_pattern_characters(const char *pattern, size_t length) {
    for (const char *special = "^$*+?.([%-"; *special; special++) {
        if (memchr(pattern, *special, length)) return true;
    }
    return false;
}

// string.find, whose search for plain text Luau writes as a loop of memchr and memcmp, quadratic
// where the text nearly matches at every position and with no interrupt in it: that search is
// libc's memmem here, which is linear. Patterns go to Luau's own find, which polls the interrupt
// at every step.
static int find_without_quadratic_search(lua_State *L) {
    size_t length, needle_length;
    const char *text = luaL_checklstring(L, 1, &length);
    const char *needle = luaL_checklstring(L, 2, &needle_length);
    if (!lua_toboolean(L, 4) && has_pattern_characters(needle, needle_length)) {
        int arguments = lua_gettop(L);
        lua_pushvalue(L, lua_upvalueindex(1));
        lua_insert(L, 1);
        lua_call(L, arguments, LUA_MULTRET);
        return lua_gettop(L);
    }
    int init = luaL_optinteger(L, 3, 1);
    // From the start, or counted from the end when negative.
    size_t from = init > 0 ? (size_t)init - 1 : (init == 0 || (size_t)-init > length) ? 0 : length - (size_t)-init;
    const char *found = from > length ? NULL : memmem(text + from, length - from, needle, needle_length);
    if (!found) {
        lua_pushnil(L);
        return 1;
    }
    lua_pushinteger(L, (int)(found - text) + 1);
    lua_pushinteger(L, (int)(found - text + needle_length));
    return 2;
}

// Swaps string.find in the table on top for the one above.
static void guard_find(lua_State *L) {
    lua_getfield(L, -1, "find");
    lua_pushcclosure(L, find_without_quadratic_search, "find", 1);
    lua_setfield(L, -2, "find");
}

// Copies the field `name` of the table at `from` into the one on top.
static void copy_field(lua_State *L, int from, const char *name) {
    lua_getfield(L, from, name);
    lua_setfield(L, -2, name);
}

// Pushes a table holding `names` of the library `library`, or all its fields when NULL.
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

// A test-only switch: with this variable set, find and sort are Luau's own, and find can run for
// good inside one C call. That hang is what the abandonment of a VM is tested with, now that no
// function of the environment has one.
#define UNGUARDED_LIBRARY_VARIABLE "MORK_UI_TEST_UNGUARDED_LIBRARY"

// Swaps table.sort in the table on top for one a watchdog can stop.
static void guard_sort(lua_State *L) {
    lua_getfield(L, -1, "sort");
    lua_pushcclosure(L, sort_polled, "sort", 1);
    lua_setfield(L, -2, "sort");
}

void luau_env_install(lua_State *L) {
    bool guarded = !getenv(UNGUARDED_LIBRARY_VARIABLE);
    luaL_openlibs(L);

    lua_newtable(L);
    int env = lua_gettop(L);
    for (size_t i = 0; i < sizeof base_functions / sizeof base_functions[0]; i++) {
        lua_getglobal(L, base_functions[i]);
        lua_setfield(L, env, base_functions[i]);
    }
    lua_pushcfunction(L, require_types_only, "require");
    lua_setfield(L, env, "require");
    for (size_t i = 0; i < sizeof pure_libraries / sizeof pure_libraries[0]; i++) {
        push_library(L, pure_libraries[i], NULL, 0);
        if (guarded && strcmp(pure_libraries[i], "table") == 0) guard_sort(L);
        lua_setreadonly(L, -1, 1);
        lua_setfield(L, env, pure_libraries[i]);
    }
    push_library(L, "string", string_functions, sizeof string_functions / sizeof string_functions[0]);
    if (guarded) guard_find(L);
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
    // Safe mode lets the compiler's fast calls skip the environment, so the built-ins that must
    // not be reachable are compiled out (luau_env_compile_options).
    lua_setsafeenv(L, LUA_GLOBALSINDEX, 1);
}
