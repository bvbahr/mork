#ifndef UI_VALUE_LUAU_H
#define UI_VALUE_LUAU_H

// The tree builder's view of a Luau value (see ui_value.h, which includes this). A node is a table
//     {tag = "button", id = "drop", onClick = ..., label = "Drop", children = {child...}}
// whose attributes are its own fields; a child is a node, a string or, to be skipped, nil or
// false (a Luau array cannot hold a nil). A leaf's text is its `text` or `label`.
//
// The builder reads through the thread's stack, never calling script code: every read is a raw
// get, so no metamethod can run, and the builder allocates nothing in the script's memory but
// what it keeps (a registry reference to each node that answers events). A UiValue is a stack
// index, good until the scope that pushed it ends; the strings read from it need no more, for the
// tree they lie in is held by the host while the build runs.

#include "lua.h"

typedef int UiValue;
typedef int UiList;   // the stack index of a table
typedef int UiKey;    // a registry reference to an attribute name
typedef int UiKept;   // a registry reference
typedef int UiScope;  // what the stack held when it began

// The thread the builder reads; set by the host before a build.
extern thread_local lua_State *ui_L;

static inline UiScope uv_scope(void) {
    return lua_gettop(ui_L);
}

static inline void uv_unscope(UiScope scope) {
    lua_settop(ui_L, scope);
}

static inline UiValue uv_nil(void) {
    lua_pushnil(ui_L);
    return lua_gettop(ui_L);
}

static inline bool uv_is_nil(UiValue v) {
    return lua_isnil(ui_L, v);
}

// A child that is left out, so that scripts can write `cond and node`: nil, or false, as a Luau
// array cannot hold a nil among its elements.
static inline bool uv_is_skipped(UiValue v) {
    return lua_isnil(ui_L, v) || (lua_type(ui_L, v) == LUA_TBOOLEAN && !lua_toboolean(ui_L, v));
}

// A function written in Luau, as a script's own handlers are.
static inline bool uv_is_function(UiValue v) {
    return lua_isLfunction(ui_L, v);
}

static inline bool uv_is_map(UiValue v) {
    return lua_type(ui_L, v) == LUA_TTABLE;
}

static inline bool uv_truthy(UiValue v) {
    return lua_toboolean(ui_L, v);
}

static inline bool uv_number(UiValue v, double *out) {
    if (lua_type(ui_L, v) != LUA_TNUMBER) return false;
    *out = lua_tonumber(ui_L, v);
    return true;
}

static inline bool uv_integer(UiValue v, int32_t *out) {
    double number;
    if (!uv_number(v, &number) || !(number >= INT32_MIN && number <= INT32_MAX) || number != (double)(int32_t)number) {
        return false;
    }
    *out = (int32_t)number;
    return true;
}

static inline bool uv_string(UiValue v, UiBytes *out) {
    if (lua_type(ui_L, v) != LUA_TSTRING) return false;
    size_t length;
    out->bytes = (const uint8_t *)lua_tolstring(ui_L, v, &length);
    out->length = (int32_t)length;
    return true;
}

// Luau has strings only, so its one kind of name is hashed as the keyword that Janet scripts name
// their nodes by, which is what the client's own gestures (--click <id>) look nodes up by.
static inline bool uv_name(UiValue v, UiName *out) {
    out->kind = NODE_ID_KEYWORD;
    return uv_string(v, &out->text);
}

// Pushes the field, nil when `map` is no table or lacks it.
static inline UiValue uv_field(UiValue map, UiKey key) {
    if (lua_type(ui_L, map) == LUA_TTABLE) {
        lua_getref(ui_L, key);
        lua_rawget(ui_L, map);
    } else {
        lua_pushnil(ui_L);
    }
    return lua_gettop(ui_L);
}

static inline bool uv_list(UiValue v, UiList *out, int32_t *count) {
    if (lua_type(ui_L, v) != LUA_TTABLE) return false;
    int length = lua_objlen(ui_L, v);
    *out = v;
    *count = length;
    return true;
}

static inline UiValue uv_list_at(UiList list, int32_t index) {
    lua_rawgeti(ui_L, list, index + 1);
    return lua_gettop(ui_L);
}

// Held across frames by a registry reference, which the build releases when the node's turn is
// over.
static inline UiKept uv_keep(UiValue v) {
    return lua_ref(ui_L, v);
}

static inline void uv_release(UiKept kept) {
    lua_unref(ui_L, kept);
}

static inline UiValue uv_kept(UiKept kept) {
    lua_getref(ui_L, kept);
    return lua_gettop(ui_L);
}

#endif
