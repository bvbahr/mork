#include "ui_tree.h"

#include <string.h>

#include "cimgui.h"

typedef struct Node {
    Janet tag;
    Janet attrs;  // nil when the node has none
    const Janet *children;
    int32_t child_count;
} Node;

static void draw_node(Janet value, UiWalk *walk);

static void draw_bad(const char *why, Janet value) {
    const ImVec4 red = {1.0f, 0.35f, 0.35f, 1.0f};
    igTextColored(red, "bad node: %s: %s", why, (const char *)janet_formatc("%q", value));
}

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

static Janet attr(const Node *node, const char *name) {
    if (janet_checktype(node->attrs, JANET_NIL)) return janet_wrap_nil();
    return janet_get(node->attrs, janet_ckeywordv(name));
}

static void draw_children(const Node *node, UiWalk *walk) {
    for (int32_t i = 0; i < node->child_count; i++) {
        Janet child = node->children[i];
        if (janet_checktype(child, JANET_NIL)) continue;
        if (janet_checktype(child, JANET_STRING)) {
            const uint8_t *text = janet_unwrap_string(child);
            igTextUnformattedEx((const char *)text, (const char *)text + janet_string_length(text));
        } else {
            draw_node(child, walk);
        }
    }
}

static void draw_window(const Node *node, UiWalk *walk, Janet value) {
    Janet title = attr(node, "title");
    if (!janet_checktype(title, JANET_STRING)) {
        draw_bad(":window needs a string :title", value);
        return;
    }
    if (igBegin((const char *)janet_unwrap_string(title), NULL, 0)) draw_children(node, walk);
    igEnd();
}

static void draw_text(const Node *node, Janet value) {
    JanetBuffer *line = janet_buffer(64);
    for (int32_t i = 0; i < node->child_count; i++) {
        Janet child = node->children[i];
        if (janet_checktype(child, JANET_NIL)) continue;
        if (!janet_checktype(child, JANET_STRING)) {
            draw_bad(":text holds only strings", value);
            return;
        }
        janet_buffer_push_string(line, janet_unwrap_string(child));
    }
    igTextUnformattedEx((const char *)line->data, (const char *)line->data + line->count);
}

static void locate(const char *id, UiWalk *walk) {
    if (!walk->locate_id || strcmp(walk->locate_id, id) != 0) return;
    ImVec2 min = igGetItemRectMin();
    ImVec2 max = igGetItemRectMax();
    walk->located = true;
    walk->located_x = (min.x + max.x) * 0.5f;
    walk->located_y = (min.y + max.y) * 0.5f;
}

static void draw_button(const Node *node, UiWalk *walk, Janet value) {
    Janet id = attr(node, "id");
    if (!janet_checktypes(id, JANET_TFLAG_KEYWORD | JANET_TFLAG_STRING)) {
        draw_bad(":button needs a keyword or string :id", value);
        return;
    }
    if (node->child_count != 1 || !janet_checktype(node->children[0], JANET_STRING)) {
        draw_bad(":button holds exactly one string label", value);
        return;
    }
    // The id, not the label, identifies the button, so a label can change without losing a press.
    const char *id_text = (const char *)janet_unwrap_string(id);
    igPushID(id_text);
    bool clicked = igButton((const char *)janet_unwrap_string(node->children[0]));
    igPopID();
    locate(id_text, walk);

    Janet on_click = attr(node, "on-click");
    if (clicked && !janet_checktype(on_click, JANET_NIL)) walk->emit(on_click, walk->user);
}

static void draw_node(Janet value, UiWalk *walk) {
    Node node;
    const char *why;
    if (!parse_node(value, &node, &why)) {
        draw_bad(why, value);
        return;
    }
    if (janet_keyeq(node.tag, "window")) {
        draw_window(&node, walk, value);
    } else if (janet_keyeq(node.tag, "text")) {
        draw_text(&node, value);
    } else if (janet_keyeq(node.tag, "button")) {
        draw_button(&node, walk, value);
    } else {
        draw_bad("unknown tag", value);
    }
}

void ui_tree_draw(Janet tree, UiWalk *walk) {
    walk->located = false;
    draw_node(tree, walk);
}
