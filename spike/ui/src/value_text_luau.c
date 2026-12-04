#include "value_text_luau.h"

#include <ctype.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#include "lualib.h"
#include "text_writer.h"

// A table level reads a key and a value above its table, and a nested value above those.
enum { STACK_PER_LEVEL = 4 };

static void put_value(lua_State *L, TextWriter *w, int index, int depth);

static bool is_identifier(const char *text, size_t length) {
    if (length == 0 || !(isalpha((unsigned char)text[0]) || text[0] == '_')) return false;
    for (size_t i = 1; i < length; i++) {
        if (!(isalnum((unsigned char)text[i]) || text[i] == '_')) return false;
    }
    return true;
}

static void put_key(lua_State *L, TextWriter *w, int key) {
    char number[32];
    size_t length;
    switch (lua_type(L, key)) {
    case LUA_TSTRING: {
        const char *text = lua_tolstring(L, key, &length);
        if (is_identifier(text, length)) {
            text_put(w, text, length);
        } else {
            text_put_c(w, "[");
            text_put_quoted(w, (const uint8_t *)text, (int32_t)length);
            text_put_c(w, "]");
        }
        break;
    }
    case LUA_TNUMBER:
        snprintf(number, sizeof number, "[%.17g]", lua_tonumber(L, key));
        text_put_c(w, number);
        break;
    default:
        text_put_c(w, "[<");
        text_put_c(w, lua_typename(L, lua_type(L, key)));
        text_put_c(w, ">]");
        break;
    }
}

// Whether the key at `key` is one of the sequence 1..`length`, which a table prints first, as a list.
static bool in_sequence(lua_State *L, int key, int length) {
    if (lua_type(L, key) != LUA_TNUMBER) return false;
    double number = lua_tonumber(L, key);
    return number >= 1 && number <= length && number == (double)(int)number;
}

static void put_table(lua_State *L, TextWriter *w, int table, int depth) {
    int length = lua_objlen(L, table);
    bool first = true;
    text_put_c(w, "{");
    for (int i = 1; i <= length && text_step(w); i++) {
        if (!first) text_put_c(w, ", ");
        first = false;
        lua_rawgeti(L, table, i);
        put_value(L, w, lua_gettop(L), depth + 1);
        lua_pop(L, 1);
    }
    lua_pushnil(L);
    while (!w->cut && lua_next(L, table)) {
        int key = lua_gettop(L) - 1;
        if (!in_sequence(L, key, length) && text_step(w)) {
            if (!first) text_put_c(w, ", ");
            first = false;
            put_key(L, w, key);
            text_put_c(w, " = ");
            put_value(L, w, key + 1, depth + 1);
        }
        lua_pop(L, 1);
    }
    lua_settop(L, table);
    text_put_c(w, "}");
}

static void put_value(lua_State *L, TextWriter *w, int index, int depth) {
    if (!text_step(w)) return;
    if (depth > TEXT_WRITER_MAX_DEPTH) {
        w->cut = true;
        return;
    }
    char number[32];
    size_t length;
    switch (lua_type(L, index)) {
    case LUA_TNIL:
        text_put_c(w, "nil");
        break;
    case LUA_TBOOLEAN:
        text_put_c(w, lua_toboolean(L, index) ? "true" : "false");
        break;
    case LUA_TNUMBER:
        snprintf(number, sizeof number, "%.17g", lua_tonumber(L, index));
        text_put_c(w, number);
        break;
    case LUA_TSTRING: {
        const char *text = lua_tolstring(L, index, &length);
        text_put_quoted(w, (const uint8_t *)text, (int32_t)length);
        break;
    }
    case LUA_TTABLE:
        put_table(L, w, index, depth);
        break;
    default:
        text_put_c(w, "<");
        text_put_c(w, lua_typename(L, lua_type(L, index)));
        text_put_c(w, ">");
        break;
    }
}

void value_text_luau(lua_State *L, int index, char *out, size_t size) {
    TextWriter w;
    if (!text_writer_begin(&w, out, size)) return;
    int top = lua_gettop(L);
    if (lua_checkstack(L, (TEXT_WRITER_MAX_DEPTH + 2) * STACK_PER_LEVEL)) {
        put_value(L, &w, lua_absindex(L, index), 0);
        lua_settop(L, top);
    } else {
        w.cut = true;
    }
    text_writer_end(&w);
}
