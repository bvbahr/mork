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

bool walk_append_label(Walk *w, UiBytes label, size_t max, const char *placeholder) {
    const uint8_t *src = label.bytes;
    int32_t length = label.length;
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

bool walk_append_line(Walk *w, uint32_t line_start, UiBytes text) {
    size_t used = w->out->text_used - line_start;
    if (used + (size_t)text.length <= MAX_LINE) return walk_append(w, text.bytes, (size_t)text.length);
    if (used + (sizeof ELLIPSIS - 1) >= MAX_LINE) return true;  // already cut
    size_t fits = trim_partial_utf8((const char *)text.bytes, MAX_LINE - used - (sizeof ELLIPSIS - 1));
    return walk_append(w, text.bytes, fits) && walk_append(w, ELLIPSIS, sizeof ELLIPSIS - 1);
}

void walk_bad(Walk *w, const char *why, UiValue value) {
    char note[192];
    UiBytes tag;
    if (uv_tag_of(value, &tag)) {
        snprintf(note, sizeof note, "bad node :%.*s: %s", tag.length < 32 ? (int)tag.length : 32, (const char *)tag.bytes, why);
    } else {
        snprintf(note, sizeof note, "bad node (%s): %s", uv_type_name(value), why);
    }
    uint32_t start = w->out->text_used;
    if (walk_append(w, note, strlen(note))) walk_add_cmd(w, DRAW_BAD, start);
}

// --- attributes -------------------------------------------------------------------------------

UiValue node_attr(const Node *node, UiKey key) {
    return uv_field(node->attrs, key);
}

static bool number_in(UiValue value, double min, double max, double *out) {
    double x;
    if (!uv_number(value, &x) || !isfinite(x)) return false;
    *out = x < min ? min : x > max ? max : x;
    return true;
}

AttrRead attr_number(const Node *node, UiKey key, double min, double max, double *out) {
    UiScope scope = uv_scope();
    UiValue value = node_attr(node, key);
    AttrRead read = uv_is_nil(value) ? ATTR_ABSENT : number_in(value, min, max, out) ? ATTR_OK : ATTR_WRONG;
    uv_unscope(scope);
    return read;
}

AttrRead attr_vec2(const Node *node, UiKey key, double min, double max, float out[2]) {
    UiScope scope = uv_scope();
    UiValue value = node_attr(node, key);
    AttrRead read = ATTR_ABSENT;
    if (!uv_is_nil(value)) {
        UiList items;
        int32_t count;
        double x, y;
        read = uv_list(value, &items, &count) && count == 2 && number_in(uv_list_at(items, 0), min, max, &x)
                       && number_in(uv_list_at(items, 1), min, max, &y)
                   ? ATTR_OK
                   : ATTR_WRONG;
        if (read == ATTR_OK) {
            out[0] = (float)x;
            out[1] = (float)y;
        }
    }
    uv_unscope(scope);
    return read;
}

AttrRead attr_color(const Node *node, UiKey key, uint32_t *out) {
    UiScope scope = uv_scope();
    UiValue value = node_attr(node, key);
    AttrRead read = ATTR_ABSENT;
    if (!uv_is_nil(value)) {
        UiList items;
        int32_t count;
        read = uv_list(value, &items, &count) && count >= 3 && count <= 4 ? ATTR_OK : ATTR_WRONG;
        uint32_t rgba = 0;
        for (int32_t i = 0; read == ATTR_OK && i < 4; i++) {
            double channel = 255.0;
            if (i < count && !number_in(uv_list_at(items, i), 0.0, 255.0, &channel)) read = ATTR_WRONG;
            rgba |= (uint32_t)lround(channel) << (8 * i);
        }
        if (read == ATTR_OK) *out = rgba;
    }
    uv_unscope(scope);
    return read;
}

AttrRead attr_label(const Node *node, UiKey key, UiBytes *out) {
    UiValue value = node_attr(node, key);
    if (uv_is_nil(value)) return ATTR_ABSENT;
    return uv_string(value, out) ? ATTR_OK : ATTR_WRONG;
}

bool attr_truthy(const Node *node, UiKey key) {
    UiScope scope = uv_scope();
    bool truthy = uv_truthy(node_attr(node, key));
    uv_unscope(scope);
    return truthy;
}

bool node_identity(const Node *node, uint64_t *id) {
    UiValue value = node_attr(node, ui_keys.id);
    if (uv_is_nil(value)) {
        *id = node->path;
        return true;
    }
    UiName name;
    if (!uv_name(value, &name)) return false;
    *id = node_id_explicit(name.kind, name.text.bytes, (size_t)name.text.length);
    return true;
}
