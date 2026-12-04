#ifndef UI_BUILD_H
#define UI_BUILD_H

// The tree builder's insides, shared by its parts: the walk and its budgets (ui_walk.c), the
// identities and containers (ui_tree.c) and the leaf nodes (ui_leaves.c).

#include <stdbool.h>
#include <stdint.h>
#include <threads.h>

#include "draw_list.h"
#include "janet.h"
#include "ui_tree.h"

typedef struct Walk {
    UiTreeBuilder *builder;
    DrawList *out;
    int nodes;
} Walk;

typedef struct Node {
    Janet value;
    Janet tag;
    Janet attrs;  // nil when the node has none
    const Janet *children;
    int32_t child_count;
    int depth;
    uint64_t path;
} Node;

// Attribute keys, interned once per VM so lookups never allocate.
typedef struct UiKeys {
    Janet title, id, on_click, color, size, anchor, offset, bare, columns, gap, border, value, label,
        count, selected, meter, drag, on_drop, tooltip, menu;
} UiKeys;
extern thread_local UiKeys ui_keys;

// --- the walk (ui_walk.c) ---------------------------------------------------------------------

bool walk_stopped(const Walk *w);
// Counts one node visited; false once the walk is over its budget.
bool walk_visit(Walk *w);
bool walk_append(Walk *w, const void *bytes, size_t length);
// Adds a command whose text is everything appended since `text_start`.
uint32_t walk_add_cmd(Walk *w, DrawOp op, uint32_t text_start);
// Appends a title or label as ImGui may safely read it: cut at a NUL and to `max` bytes, with no
// "##" (ImGui's id marker) and no trailing '#', and `placeholder` when nothing is left.
bool walk_append_label(Walk *w, const uint8_t *src, int32_t length, size_t max, const char *placeholder);
// Appends a script string as one line's worth of text, cut in all to the line limit.
bool walk_append_line(Walk *w, uint32_t line_start, const uint8_t *text, int32_t length);
// Notes, in place of a node, why it was not drawn.
void walk_bad(Walk *w, const char *why, Janet value);

// Attribute readers. Each leaves `out` alone and returns ATTR_ABSENT when the node lacks it, and
// ATTR_WRONG when it has the wrong shape; numbers are clamped into range.
typedef enum { ATTR_ABSENT, ATTR_OK, ATTR_WRONG } AttrRead;
Janet node_attr(const Node *node, Janet key);
AttrRead attr_number(const Node *node, Janet key, double min, double max, double *out);
AttrRead attr_vec2(const Node *node, Janet key, double min, double max, float out[2]);
AttrRead attr_color(const Node *node, Janet key, uint32_t *out);
AttrRead attr_label(const Node *node, Janet key, const uint8_t **text, int32_t *length);
bool attr_truthy(const Node *node, Janet key);
// An :id as a node id, else the node's path; false when :id is neither keyword nor string.
bool node_identity(const Node *node, uint64_t *id);

// --- identities and containers (ui_tree.c) ----------------------------------------------------

void build_node(Walk *w, Janet value, int depth, uint64_t path);
// Records an interactive node's values; false when another node this build has the id.
bool add_target(UiTreeBuilder *builder, uint64_t id, Janet on_click, Janet drag, Janet on_drop);
// Builds a :tooltip and a :menu after the item keyed `id`, once it is drawn.
void build_item_extras(Walk *w, const Node *node, uint64_t id, uint32_t item_cmd);

// --- leaves (ui_leaves.c) ---------------------------------------------------------------------

void build_text(Walk *w, const Node *node);
void build_button(Walk *w, const Node *node);
void build_menu_item(Walk *w, const Node *node);
void build_slot(Walk *w, const Node *node);
void build_bar(Walk *w, const Node *node);
void build_space(Walk *w, const Node *node);

#endif
