#include <math.h>
#include <stdio.h>
#include <string.h>

#include "node_id.h"
#include "ui_build.h"

// The most bytes one line of text takes; a longer one is cut and ends in "...".
enum { MAX_LINE = 4096 };

static const char ELLIPSIS[] = "...";

// --- budgets ----------------------------------------------------------------------------------

bool walk_stopped(const Walk *w) {
    return w->out->cut != DRAW_CUT_NONE;
}

bool walk_visit(Walk *w) {
    if (walk_stopped(w)) return false;
    if (w->nodes == DRAW_LIST_MAX_NODES) {
        w->out->cut = DRAW_CUT_NODES;
        return false;
    }
    w->nodes++;
    return true;
}

bool walk_append(Walk *w, const void *bytes, size_t length) {
    if (walk_stopped(w)) return false;
    if (length > DRAW_LIST_MAX_TEXT - w->out->text_used) {
        w->out->cut = DRAW_CUT_TEXT;
        return false;
    }
    memcpy(w->out->text + w->out->text_used, bytes, length);
    w->out->text_used += (uint32_t)length;
    return true;
}

// The list always has room: no node adds more commands than DRAW_LIST_MAX_CMDS allows it.
uint32_t walk_add_cmd(Walk *w, DrawOp op, uint32_t text_start) {
    uint32_t index = w->out->cmd_count++;
    w->out->cmds[index] = (DrawCmd){
        .op = (uint8_t)op,
        .text = text_start,
        .length = w->out->text_used - text_start,
    };
    return index;
}

// --- text -------------------------------------------------------------------------------------

static bool is_continuation(uint8_t byte) {
    return (byte & 0xC0) == 0x80;
}

static size_t utf8_sequence_length(uint8_t lead) {
    return lead >= 0xF0 ? 4 : lead >= 0xE0 ? 3 : lead >= 0xC0 ? 2 : 1;
}

// Drops a UTF-8 sequence that a cut at `length` left incomplete.
static size_t trim_partial_utf8(const char *text, size_t length) {
    size_t lead = length;
    while (lead > 0 && is_continuation((uint8_t)text[lead - 1])) lead--;
    if (lead == 0) return length;
    lead--;
    return lead + utf8_sequence_length((uint8_t)text[lead]) > length ? lead : length;
}

bool walk_append_label(Walk *w, const uint8_t *src, int32_t length, size_t max, const char *placeholder) {
    char clean[DRAW_LIST_MAX_LABEL];
    size_t n = 0;
    int32_t i = 0;
    for (; i < length && src[i] != '\0' && n < max; i++) {
        if (src[i] == '#' && n > 0 && clean[n - 1] == '#') continue;
        clean[n++] = (char)src[i];
    }
    if (n == max && i < length && src[i] != '\0') n = trim_partial_utf8(clean, n);
    while (n > 0 && clean[n - 1] == '#') n--;
    return n > 0 ? walk_append(w, clean, n) : walk_append(w, placeholder, strlen(placeholder));
}

bool walk_append_line(Walk *w, uint32_t line_start, const uint8_t *text, int32_t length) {
    size_t used = w->out->text_used - line_start;
    if (used + (size_t)length <= MAX_LINE) return walk_append(w, text, (size_t)length);
    if (used + (sizeof ELLIPSIS - 1) >= MAX_LINE) return true;  // already cut
    size_t fits = trim_partial_utf8((const char *)text, MAX_LINE - used - (sizeof ELLIPSIS - 1));
    return walk_append(w, text, fits) && walk_append(w, ELLIPSIS, sizeof ELLIPSIS - 1);
}

void walk_bad(Walk *w, const char *why, Janet value) {
    char note[192];
    const Janet *items;
    int32_t count;
    if (janet_indexed_view(value, &items, &count) && count > 0 && janet_checktype(items[0], JANET_KEYWORD)) {
        const uint8_t *tag = janet_unwrap_keyword(items[0]);
        int32_t tag_length = janet_string_length(tag);
        snprintf(note, sizeof note, "bad node :%.*s: %s", tag_length < 32 ? (int)tag_length : 32, (const char *)tag, why);
    } else {
        snprintf(note, sizeof note, "bad node (%s): %s", janet_type_names[janet_type(value)], why);
    }
    uint32_t start = w->out->text_used;
    if (walk_append(w, note, strlen(note))) walk_add_cmd(w, DRAW_BAD, start);
}

// --- attributes -------------------------------------------------------------------------------

Janet node_attr(const Node *node, Janet key) {
    if (janet_checktype(node->attrs, JANET_NIL)) return janet_wrap_nil();
    return janet_get(node->attrs, key);
}

static bool number_in(Janet value, double min, double max, double *out) {
    if (!janet_checktype(value, JANET_NUMBER)) return false;
    double x = janet_unwrap_number(value);
    if (!isfinite(x)) return false;
    *out = x < min ? min : x > max ? max : x;
    return true;
}

AttrRead attr_number(const Node *node, Janet key, double min, double max, double *out) {
    Janet value = node_attr(node, key);
    if (janet_checktype(value, JANET_NIL)) return ATTR_ABSENT;
    return number_in(value, min, max, out) ? ATTR_OK : ATTR_WRONG;
}

AttrRead attr_vec2(const Node *node, Janet key, double min, double max, float out[2]) {
    Janet value = node_attr(node, key);
    if (janet_checktype(value, JANET_NIL)) return ATTR_ABSENT;
    const Janet *items;
    int32_t count;
    double x, y;
    if (!janet_indexed_view(value, &items, &count) || count != 2 || !number_in(items[0], min, max, &x)
        || !number_in(items[1], min, max, &y)) {
        return ATTR_WRONG;
    }
    out[0] = (float)x;
    out[1] = (float)y;
    return ATTR_OK;
}

AttrRead attr_color(const Node *node, Janet key, uint32_t *out) {
    Janet value = node_attr(node, key);
    if (janet_checktype(value, JANET_NIL)) return ATTR_ABSENT;
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count < 3 || count > 4) return ATTR_WRONG;
    uint32_t rgba = 0;
    for (int32_t i = 0; i < 4; i++) {
        double channel = 255.0;
        if (i < count && !number_in(items[i], 0.0, 255.0, &channel)) return ATTR_WRONG;
        rgba |= (uint32_t)lround(channel) << (8 * i);
    }
    *out = rgba;
    return ATTR_OK;
}

AttrRead attr_label(const Node *node, Janet key, const uint8_t **text, int32_t *length) {
    Janet value = node_attr(node, key);
    if (janet_checktype(value, JANET_NIL)) return ATTR_ABSENT;
    if (!janet_checktype(value, JANET_STRING)) return ATTR_WRONG;
    *text = janet_unwrap_string(value);
    *length = janet_string_length(*text);
    return ATTR_OK;
}

bool attr_truthy(const Node *node, Janet key) {
    return janet_truthy(node_attr(node, key));
}

bool node_identity(const Node *node, uint64_t *id) {
    Janet value = node_attr(node, ui_keys.id);
    if (janet_checktype(value, JANET_NIL)) {
        *id = node->path;
        return true;
    }
    if (janet_checktype(value, JANET_KEYWORD)) {
        const uint8_t *bytes = janet_unwrap_keyword(value);
        *id = node_id_explicit(NODE_ID_KEYWORD, bytes, (size_t)janet_string_length(bytes));
        return true;
    }
    if (janet_checktype(value, JANET_STRING)) {
        const uint8_t *bytes = janet_unwrap_string(value);
        *id = node_id_explicit(NODE_ID_STRING, bytes, (size_t)janet_string_length(bytes));
        return true;
    }
    return false;
}
