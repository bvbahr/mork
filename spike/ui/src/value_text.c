#include "value_text.h"

#include <stdbool.h>
#include <stdio.h>
#include <string.h>

#include "text_writer.h"

static void put_value(TextWriter *w, Janet value, int depth);

static void put_items(TextWriter *w, const char *open, const Janet *items, int32_t count, const char *close, int depth) {
    text_put_c(w, open);
    for (int32_t i = 0; i < count && !w->cut; i++) {
        if (i > 0) text_put_c(w, " ");
        put_value(w, items[i], depth + 1);
    }
    text_put_c(w, close);
}

static void put_pairs(TextWriter *w, const char *open, const JanetKV *kvs, int32_t capacity, int depth) {
    text_put_c(w, open);
    bool first = true;
    for (int32_t i = 0; i < capacity && text_step(w); i++) {
        if (janet_checktype(kvs[i].key, JANET_NIL)) continue;
        if (!first) text_put_c(w, " ");
        put_value(w, kvs[i].key, depth + 1);
        text_put_c(w, " ");
        put_value(w, kvs[i].value, depth + 1);
        first = false;
    }
    text_put_c(w, "}");
}

static void put_value(TextWriter *w, Janet value, int depth) {
    if (!text_step(w)) return;
    if (depth > TEXT_WRITER_MAX_DEPTH) {
        w->cut = true;
        return;
    }
    char number[32];
    switch (janet_type(value)) {
    case JANET_NIL:
        text_put_c(w, "nil");
        break;
    case JANET_BOOLEAN:
        text_put_c(w, janet_unwrap_boolean(value) ? "true" : "false");
        break;
    case JANET_NUMBER:
        snprintf(number, sizeof number, "%.17g", janet_unwrap_number(value));
        text_put_c(w, number);
        break;
    case JANET_STRING:
        text_put_quoted(w, janet_unwrap_string(value), janet_string_length(janet_unwrap_string(value)));
        break;
    case JANET_KEYWORD:
        text_put_c(w, ":");
        text_put(w, (const char *)janet_unwrap_keyword(value), (size_t)janet_string_length(janet_unwrap_keyword(value)));
        break;
    case JANET_SYMBOL:
        text_put(w, (const char *)janet_unwrap_symbol(value), (size_t)janet_string_length(janet_unwrap_symbol(value)));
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
        text_put_c(w, "<");
        text_put_c(w, janet_type_names[janet_type(value)]);
        text_put_c(w, ">");
        break;
    }
}

void value_text(Janet value, char *out, size_t size) {
    TextWriter w;
    if (!text_writer_begin(&w, out, size)) return;
    put_value(&w, value, 0);
    text_writer_end(&w);
}
