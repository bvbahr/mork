#include "ui_tree.h"

#include <stdio.h>
#include <string.h>
#include <threads.h>

#include "node_id.h"

// The most bytes one line of text takes; a longer one is cut and ends in "...".
enum { MAX_LINE = 4096 };

static const char ELLIPSIS[] = "...";

typedef struct Node {
    Janet tag;
    Janet attrs;  // nil when the node has none
    const Janet *children;
    int32_t child_count;
} Node;

typedef struct Walk {
    UiTreeBuilder *builder;
    DrawList *out;
    int nodes;
} Walk;

// Attribute keys, interned and rooted once per VM so lookups never allocate; each VM runs on its
// own thread.
static thread_local struct {
    Janet title, id, on_click;
} keys;

void ui_tree_bind_keys(void) {
    keys.title = janet_ckeywordv("title");
    keys.id = janet_ckeywordv("id");
    keys.on_click = janet_ckeywordv("on-click");
    janet_gcroot(keys.title);
    janet_gcroot(keys.id);
    janet_gcroot(keys.on_click);
}

// --- the list ---------------------------------------------------------------------------------

static bool stopped(const Walk *w) {
    return w->out->cut != DRAW_CUT_NONE;
}

// Counts one node visited; false once the walk is over its budget.
static bool visit(Walk *w) {
    if (stopped(w)) return false;
    if (w->nodes == DRAW_LIST_MAX_NODES) {
        w->out->cut = DRAW_CUT_NODES;
        return false;
    }
    w->nodes++;
    return true;
}

static bool append(Walk *w, const void *bytes, size_t length) {
    if (stopped(w)) return false;
    if (length > DRAW_LIST_MAX_TEXT - w->out->text_used) {
        w->out->cut = DRAW_CUT_TEXT;
        return false;
    }
    memcpy(w->out->text + w->out->text_used, bytes, length);
    w->out->text_used += (uint32_t)length;
    return true;
}

// Adds a command whose text is everything appended since `text_start`. Every visited node adds
// at most one, and a window one more to end it, so the list always has room.
static uint32_t add_cmd(Walk *w, DrawOp op, uint32_t text_start) {
    uint32_t index = w->out->cmd_count++;
    w->out->cmds[index] = (DrawCmd){
        .op = (uint8_t)op,
        .text = text_start,
        .length = w->out->text_used - text_start,
    };
    return index;
}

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

// Appends a title or label as ImGui may safely read it: cut at a NUL and to `max` bytes, with no
// "##" (ImGui's id marker) and no trailing '#', and `placeholder` when nothing is left.
static bool append_label(Walk *w, const uint8_t *src, int32_t length, size_t max, const char *placeholder) {
    char clean[DRAW_LIST_MAX_LABEL];
    size_t n = 0;
    int32_t i = 0;
    for (; i < length && src[i] != '\0' && n < max; i++) {
        if (src[i] == '#' && n > 0 && clean[n - 1] == '#') continue;
        clean[n++] = (char)src[i];
    }
    if (n == max && i < length && src[i] != '\0') n = trim_partial_utf8(clean, n);
    while (n > 0 && clean[n - 1] == '#') n--;
    return n > 0 ? append(w, clean, n) : append(w, placeholder, strlen(placeholder));
}

// Appends a script string as one line's worth of text, cut to MAX_LINE bytes in all.
static bool append_line(Walk *w, uint32_t line_start, const uint8_t *text, int32_t length) {
    size_t used = w->out->text_used - line_start;
    if (used + (size_t)length <= MAX_LINE) return append(w, text, (size_t)length);
    size_t fits = trim_partial_utf8((const char *)text, MAX_LINE - used - (sizeof ELLIPSIS - 1));
    return append(w, text, fits) && append(w, ELLIPSIS, sizeof ELLIPSIS - 1);
}

// Notes why a node was not drawn, naming its tag when it has one, else the value's type.
static void add_bad(Walk *w, const char *why, Janet value) {
    char note[160];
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
    if (append(w, note, strlen(note))) add_cmd(w, DRAW_BAD, start);
}

// --- per-frame identities ---------------------------------------------------------------------

// A slot for the window keyed `key`: the one it had, else the least recently used. -1 when
// another window this build has the key, -2 when every slot is taken this build.
static int take_window_slot(UiTreeBuilder *builder, uint64_t key) {
    int best = -1;
    for (int s = 0; s < DRAW_LIST_MAX_WINDOWS; s++) {
        UiWindowSlot *slot = &builder->windows[s];
        if (slot->build != 0 && slot->key == key) {
            if (slot->build == builder->build) return -1;
            slot->build = builder->build;
            return s;
        }
        if (slot->build != builder->build && (best < 0 || slot->build < builder->windows[best].build)) best = s;
    }
    if (best < 0) return -2;
    builder->windows[best] = (UiWindowSlot){.key = key, .build = builder->build};
    return best;
}

// Records a button's click target; false when another button this build has the id.
static bool add_target(UiTreeBuilder *builder, uint64_t id, Janet on_click) {
    const uint64_t mask = UI_TREE_TARGET_SLOTS - 1;
    for (uint64_t probe = id & mask;; probe = (probe + 1) & mask) {
        UiTarget *target = &builder->targets[probe];
        if (target->build != builder->build) {
            *target = (UiTarget){.id = id, .build = builder->build, .on_click = on_click};
            return true;
        }
        if (target->id == id) return false;
    }
}

void ui_tree_forget_targets(UiTreeBuilder *builder) {
    // Targets count only for the current build.
    builder->build++;
}

bool ui_tree_target(const UiTreeBuilder *builder, uint64_t id, Janet *on_click) {
    const uint64_t mask = UI_TREE_TARGET_SLOTS - 1;
    for (uint64_t probe = id & mask;; probe = (probe + 1) & mask) {
        const UiTarget *target = &builder->targets[probe];
        if (target->build != builder->build) return false;
        if (target->id == id) {
            *on_click = target->on_click;
            return !janet_checktype(*on_click, JANET_NIL);
        }
    }
}

// An explicit :id as a node id; false when the value is not a keyword or string.
static bool explicit_id(Janet value, uint64_t *id) {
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

// --- nodes ------------------------------------------------------------------------------------

static void build_node(Walk *w, Janet value, int depth, uint64_t path);

static bool parse_node(Janet value, Node *node, const char **why) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count == 0) {
        *why = "not a non-empty tuple";
        return false;
    }
    if (!janet_checktype(items[0], JANET_KEYWORD)) {
        *why = "tag is not a keyword";
        return false;
    }
    node->tag = items[0];
    bool has_attrs = count > 1 && janet_checktypes(items[1], JANET_TFLAG_DICTIONARY);
    node->attrs = has_attrs ? items[1] : janet_wrap_nil();
    node->children = items + (has_attrs ? 2 : 1);
    node->child_count = count - (has_attrs ? 2 : 1);
    return true;
}

static Janet attr(const Node *node, Janet key) {
    if (janet_checktype(node->attrs, JANET_NIL)) return janet_wrap_nil();
    return janet_get(node->attrs, key);
}

static void add_string(Walk *w, Janet string) {
    const uint8_t *text = janet_unwrap_string(string);
    uint32_t start = w->out->text_used;
    if (append_line(w, start, text, janet_string_length(text))) add_cmd(w, DRAW_TEXT, start);
}

static void build_children(Walk *w, const Node *node, int depth, uint64_t path) {
    for (int32_t i = 0; i < node->child_count && !stopped(w); i++) {
        Janet child = node->children[i];
        if (janet_checktype(child, JANET_NIL)) {
            visit(w);
        } else if (janet_checktype(child, JANET_STRING)) {
            if (visit(w)) add_string(w, child);
        } else {
            build_node(w, child, depth + 1, node_id_child(path, (uint32_t)i));
        }
    }
}

static void build_window(Walk *w, const Node *node, Janet value, int depth, uint64_t path) {
    Janet title = attr(node, keys.title);
    if (!janet_checktype(title, JANET_STRING)) {
        add_bad(w, ":window needs a string :title", value);
        return;
    }
    const uint8_t *title_text = janet_unwrap_string(title);
    Janet id = attr(node, keys.id);
    uint64_t key;
    if (janet_checktype(id, JANET_NIL)) {
        key = node_id_explicit(NODE_ID_TITLE, title_text, (size_t)janet_string_length(title_text));
    } else if (!explicit_id(id, &key)) {
        add_bad(w, ":window's :id must be a keyword or string", value);
        return;
    }
    int slot = take_window_slot(w->builder, key);
    if (slot == -1) {
        add_bad(w, "another window has this :id or title", value);
        return;
    }
    if (slot == -2) {
        add_bad(w, "more windows than the UI allows", value);
        return;
    }
    uint32_t start = w->out->text_used;
    if (!append_label(w, title_text, janet_string_length(title_text), DRAW_LIST_MAX_TITLE, "(untitled)")) return;
    uint32_t begin = add_cmd(w, DRAW_WINDOW, start);
    w->out->cmds[begin].slot = (uint8_t)slot;
    build_children(w, node, depth, path);
    w->out->cmds[begin].end = add_cmd(w, DRAW_WINDOW_END, w->out->text_used);
}

// The strings run together on one line.
static void build_text(Walk *w, const Node *node, Janet value) {
    uint32_t start = w->out->text_used;
    for (int32_t i = 0; i < node->child_count; i++) {
        if (!visit(w)) return;
        Janet child = node->children[i];
        if (janet_checktype(child, JANET_NIL)) continue;
        if (!janet_checktype(child, JANET_STRING)) {
            w->out->text_used = start;
            add_bad(w, ":text holds only strings", value);
            return;
        }
        const uint8_t *text = janet_unwrap_string(child);
        if (!append_line(w, start, text, janet_string_length(text))) return;
    }
    add_cmd(w, DRAW_TEXT, start);
}

static void build_button(Walk *w, const Node *node, Janet value, uint64_t path) {
    Janet id_value = attr(node, keys.id);
    uint64_t id = path;
    if (!janet_checktype(id_value, JANET_NIL) && !explicit_id(id_value, &id)) {
        add_bad(w, ":button's :id must be a keyword or string", value);
        return;
    }
    if (node->child_count != 1 || !janet_checktype(node->children[0], JANET_STRING)) {
        add_bad(w, ":button holds exactly one string label", value);
        return;
    }
    if (!add_target(w->builder, id, attr(node, keys.on_click))) {
        add_bad(w, "another button has this :id", value);
        return;
    }
    const uint8_t *label = janet_unwrap_string(node->children[0]);
    uint32_t start = w->out->text_used;
    if (!append_label(w, label, janet_string_length(label), DRAW_LIST_MAX_LABEL, "(no label)")) return;
    w->out->cmds[add_cmd(w, DRAW_BUTTON, start)].id = id;
}

static void build_node(Walk *w, Janet value, int depth, uint64_t path) {
    if (!visit(w)) return;
    if (depth > DRAW_LIST_MAX_DEPTH) {
        add_bad(w, "nested too deep", value);
        return;
    }
    Node node;
    const char *why;
    if (!parse_node(value, &node, &why)) {
        add_bad(w, why, value);
        return;
    }
    if (janet_keyeq(node.tag, "window")) {
        build_window(w, &node, value, depth, path);
    } else if (janet_keyeq(node.tag, "text")) {
        build_text(w, &node, value);
    } else if (janet_keyeq(node.tag, "button")) {
        build_button(w, &node, value, path);
    } else {
        add_bad(w, "unknown tag", value);
    }
}

void ui_tree_build(UiTreeBuilder *builder, Janet tree, DrawList *out) {
    builder->build++;
    out->cmd_count = 0;
    out->text_used = 0;
    out->cut = DRAW_CUT_NONE;
    Walk w = {.builder = builder, .out = out};
    build_node(&w, tree, 1, NODE_ID_ROOT);
}
