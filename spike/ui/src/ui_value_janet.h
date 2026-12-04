#ifndef UI_VALUE_JANET_H
#define UI_VALUE_JANET_H

// The tree builder's view of a Janet value (see ui_value.h, which includes this). A node is a tuple
//     [tag attrs? child...]
// where tag is a keyword, attrs an optional struct and each child a node, a string or nil. A
// Janet value is a handle that stays valid while the tree is rooted, so nothing here needs a
// scope, and a value is kept across frames by keeping the tree.

#include "janet.h"

typedef Janet UiValue;
typedef Janet UiKey;
typedef Janet UiKept;
typedef const Janet *UiList;
typedef int UiScope;

static inline UiScope uv_scope(void) {
    return 0;
}

static inline void uv_unscope(UiScope scope) {
    (void)scope;
}

static inline UiValue uv_nil(void) {
    return janet_wrap_nil();
}

static inline bool uv_is_nil(UiValue v) {
    return janet_checktype(v, JANET_NIL);
}

// A child that is left out, so that scripts can write `when`.
static inline bool uv_is_skipped(UiValue v) {
    return janet_checktype(v, JANET_NIL);
}

static inline bool uv_is_function(UiValue v) {
    return janet_checktype(v, JANET_FUNCTION);
}

static inline bool uv_is_map(UiValue v) {
    return janet_checktypes(v, JANET_TFLAG_DICTIONARY);
}

static inline bool uv_truthy(UiValue v) {
    return janet_truthy(v);
}

static inline bool uv_number(UiValue v, double *out) {
    if (!janet_checktype(v, JANET_NUMBER)) return false;
    *out = janet_unwrap_number(v);
    return true;
}

static inline bool uv_integer(UiValue v, int32_t *out) {
    if (!janet_checkint(v)) return false;
    *out = janet_unwrap_integer(v);
    return true;
}

static inline bool uv_string(UiValue v, UiBytes *out) {
    if (!janet_checktype(v, JANET_STRING)) return false;
    out->bytes = janet_unwrap_string(v);
    out->length = janet_string_length(out->bytes);
    return true;
}

static inline bool uv_name(UiValue v, UiName *out) {
    if (janet_checktype(v, JANET_KEYWORD)) {
        out->text.bytes = janet_unwrap_keyword(v);
        out->kind = NODE_ID_KEYWORD;
    } else if (janet_checktype(v, JANET_STRING)) {
        out->text.bytes = janet_unwrap_string(v);
        out->kind = NODE_ID_STRING;
    } else {
        return false;
    }
    out->text.length = janet_string_length(out->text.bytes);
    return true;
}

static inline UiValue uv_field(UiValue map, UiKey key) {
    return uv_is_map(map) ? janet_get(map, key) : janet_wrap_nil();
}

// A list's elements, as a view; false when `v` is not a list.
static inline bool uv_list(UiValue v, UiList *out, int32_t *count) {
    return janet_indexed_view(v, out, count);
}

static inline UiValue uv_list_at(UiList list, int32_t index) {
    return list[index];
}

// A name that is a keyword, which is how Janet scripts name a kind.
static inline bool uv_keyword(UiValue v, UiName *out) {
    if (!janet_checktype(v, JANET_KEYWORD)) return false;
    out->text.bytes = janet_unwrap_keyword(v);
    out->text.length = janet_string_length(out->text.bytes);
    out->kind = NODE_ID_KEYWORD;
    return true;
}

// Held across frames: the tree stays rooted until the next one, so a handle needs nothing more.
static inline UiKept uv_keep(UiValue v) {
    return v;
}

static inline UiValue uv_kept(UiKept kept) {
    return kept;
}

#endif
