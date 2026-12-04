#include "value_text.h"

#include <stdbool.h>
#include <stdio.h>
#include <string.h>

// Past this depth a value prints as "...", which keeps the C recursion shallow.
enum { MAX_DEPTH = 16, STEPS_PER_BYTE = 4 };

static const char ELLIPSIS[] = "...";

typedef struct Writer {
    char *out;
    size_t room;  // bytes the text may take, leaving space for the ellipsis and NUL
    size_t used;
    size_t steps;  // values and empty table slots still allowed
    bool cut;
} Writer;

static void put(Writer *w, const char *text, size_t length) {
    if (w->cut) return;
    size_t fits = length < w->room - w->used ? length : w->room - w->used;
    memcpy(w->out + w->used, text, fits);
    w->used += fits;
    if (fits < length) w->cut = true;
}

static void put_c(Writer *w, const char *text) {
    put(w, text, strlen(text));
}

static bool step(Writer *w) {
    if (w->steps == 0) w->cut = true;
    if (w->cut) return false;
    w->steps--;
    return true;
}

static void put_quoted(Writer *w, const uint8_t *bytes, int32_t length) {
    put_c(w, "\"");
    for (int32_t i = 0; i < length && !w->cut; i++) {
        uint8_t c = bytes[i];
        char escaped[5];
        if (c == '"' || c == '\\') {
            snprintf(escaped, sizeof escaped, "\\%c", c);
        } else if (c < 0x20 || c == 0x7f) {
            snprintf(escaped, sizeof escaped, "\\x%02x", c);
        } else {
            escaped[0] = (char)c;
            escaped[1] = '\0';
        }
        put_c(w, escaped);
    }
    put_c(w, "\"");
}

static void put_value(Writer *w, Janet value, int depth);

static void put_items(Writer *w, const char *open, const Janet *items, int32_t count, const char *close, int depth) {
    put_c(w, open);
    for (int32_t i = 0; i < count && !w->cut; i++) {
        if (i > 0) put_c(w, " ");
        put_value(w, items[i], depth + 1);
    }
    put_c(w, close);
}

static void put_pairs(Writer *w, const char *open, const JanetKV *kvs, int32_t capacity, int depth) {
    put_c(w, open);
    bool first = true;
    for (int32_t i = 0; i < capacity && step(w); i++) {
        if (janet_checktype(kvs[i].key, JANET_NIL)) continue;
        if (!first) put_c(w, " ");
        put_value(w, kvs[i].key, depth + 1);
        put_c(w, " ");
        put_value(w, kvs[i].value, depth + 1);
        first = false;
    }
    put_c(w, "}");
}

static void put_value(Writer *w, Janet value, int depth) {
    if (!step(w)) return;
    if (depth > MAX_DEPTH) {
        w->cut = true;
        return;
    }
    char number[32];
    switch (janet_type(value)) {
    case JANET_NIL:
        put_c(w, "nil");
        break;
    case JANET_BOOLEAN:
        put_c(w, janet_unwrap_boolean(value) ? "true" : "false");
        break;
    case JANET_NUMBER:
        snprintf(number, sizeof number, "%.17g", janet_unwrap_number(value));
        put_c(w, number);
        break;
    case JANET_STRING:
        put_quoted(w, janet_unwrap_string(value), janet_string_length(janet_unwrap_string(value)));
        break;
    case JANET_KEYWORD:
        put_c(w, ":");
        put(w, (const char *)janet_unwrap_keyword(value), (size_t)janet_string_length(janet_unwrap_keyword(value)));
        break;
    case JANET_SYMBOL:
        put(w, (const char *)janet_unwrap_symbol(value), (size_t)janet_string_length(janet_unwrap_symbol(value)));
        break;
    case JANET_TUPLE: {
        const Janet *items = janet_unwrap_tuple(value);
        bool brackets = janet_tuple_flag(items) & JANET_TUPLE_FLAG_BRACKETCTOR;
        put_items(w, brackets ? "[" : "(", items, janet_tuple_length(items), brackets ? "]" : ")", depth);
        break;
    }
    case JANET_ARRAY: {
        JanetArray *array = janet_unwrap_array(value);
        put_items(w, "@[", array->data, array->count, "]", depth);
        break;
    }
    case JANET_STRUCT: {
        const JanetKV *kvs = janet_unwrap_struct(value);
        put_pairs(w, "{", kvs, janet_struct_capacity(kvs), depth);
        break;
    }
    case JANET_TABLE: {
        JanetTable *table = janet_unwrap_table(value);
        put_pairs(w, "@{", table->data, table->capacity, depth);
        break;
    }
    default:
        put_c(w, "<");
        put_c(w, janet_type_names[janet_type(value)]);
        put_c(w, ">");
        break;
    }
}

void value_text(Janet value, char *out, size_t size) {
    if (size < sizeof ELLIPSIS) {
        if (size > 0) out[0] = '\0';
        return;
    }
    Writer w = {.out = out, .room = size - sizeof ELLIPSIS, .steps = size * STEPS_PER_BYTE};
    put_value(&w, value, 0);
    if (w.cut) {
        memcpy(out + w.used, ELLIPSIS, sizeof ELLIPSIS - 1);
        w.used += sizeof ELLIPSIS - 1;
    }
    out[w.used] = '\0';
}
