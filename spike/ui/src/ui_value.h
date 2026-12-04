#ifndef UI_VALUE_H
#define UI_VALUE_H

// How the tree builder (ui_tree.c, ui_walk.c, ui_leaves.c, ui_items.c) reads a script's value, so
// that it is the same code for every script language: each host (ui_value_janet.h,
// ui_value_luau.h) gives it these types and functions, and the build picks one.
//
// A UiValue is a handle to a value of the script's tree. The builder only reads, never runs script
// code: a map is read by key, a list by index. It brackets the reads of one node or child in a
// scope, which frees what the host pushed to read them, so a host that reads through a stack stays
// bounded however wide the tree is. Only what uv_keep holds may allocate in the script's memory,
// and a host for which it does runs the build where a refused allocation unwinds to it.
//
// Terms: a map is a Janet struct or table, a Luau table with named fields; a list is a Janet
// tuple or array, a Luau table with a sequence; a name is what an :id is, a Janet keyword or
// string, a Luau string; a keyword is what a :stack's kind is, a Janet keyword, a Luau string.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <threads.h>

#include "node_id.h"

typedef struct UiBytes {
    const uint8_t *bytes;
    int32_t length;
} UiBytes;

// A name's bytes and which kind of name it is, as node ids hash them apart.
typedef struct UiName {
    UiBytes text;
    NodeIdKind kind;
} UiName;

// Attribute keys the builder reads, spelled as each host spells them.
#define UI_KEYS(X)                              \
    X(tag, "tag", "tag")                        \
    X(children, "children", "children")         \
    X(title, "title", "title")                  \
    X(id, "id", "id")                           \
    X(on_click, "on-click", "onClick")          \
    X(color, "color", "color")                  \
    X(size, "size", "size")                     \
    X(anchor, "anchor", "anchor")               \
    X(offset, "offset", "offset")               \
    X(bare, "bare", "bare")                     \
    X(columns, "columns", "columns")            \
    X(gap, "gap", "gap")                        \
    X(border, "border", "border")               \
    X(value, "value", "value")                  \
    X(label, "label", "label")                  \
    X(count, "count", "count")                  \
    X(selected, "selected", "selected")         \
    X(meter, "meter", "meter")                  \
    X(drag, "drag", "drag")                     \
    X(on_drop, "on-drop", "onDrop")             \
    X(tooltip, "tooltip", "tooltip")            \
    X(menu, "menu", "menu")                     \
    X(width, "width", "width")                  \
    X(height, "height", "height")               \
    X(cell, "cell", "cell")                     \
    X(x, "x", "x")                              \
    X(y, "y", "y")                              \
    X(w, "w", "w")                              \
    X(h, "h", "h")                              \
    X(rotated, "rotated", "rotated")            \
    X(stack, "stack", "stack")                  \
    X(kind, "kind", "kind")                     \
    X(limit, "limit", "limit")                  \
    X(pile, "pile", "pile")                     \
    X(footprint, "footprint", "footprint")      \
    X(disabled, "disabled", "disabled")         \
    X(fill, "fill", "fill")                     \
    X(footer, "footer", "footer")               \
    X(weight, "weight", "weight")               \
    X(detail, "detail", "detail")               \
    X(hint, "hint", "hint")                     \
    X(on_change, "on-change", "onChange")       \
    X(on_double_click, "on-double-click", "onDoubleClick") \
    X(dimmed, "dimmed", "dimmed")               \
    X(elapsed, "elapsed", "elapsed")            \
    X(duration, "duration", "duration")         \
    X(capacity, "capacity", "capacity")         \
    X(note, "note", "note")                     \
    X(text, "text", "text")

// The host's side: UiValue, UiKey (an interned attribute key), UiKept (a value held across frames,
// made by uv_keep during a build and read back by uv_kept while the build's tree is the last), UiList
// (the children of a node, or any list), UiScope, and the inline functions.
#ifdef MORK_UI_LUAU
#include "ui_value_luau.h"
#else
#include "ui_value_janet.h"
#endif

typedef struct UiKeys {
#define UI_KEY_FIELD(field, janet_name, luau_name) UiKey field;
    UI_KEYS(UI_KEY_FIELD)
#undef UI_KEY_FIELD
} UiKeys;
extern thread_local UiKeys ui_keys;

// A node of the tree: its tag, its attributes and its children.
typedef struct Node {
    UiValue value;
    UiValue attrs;  // nil when the node has none
    UiBytes tag;
    UiList children;
    int32_t child_count;
    int depth;
    uint64_t path;
} Node;

// What a read finds: nothing, a value of the right shape, or one of the wrong shape.
typedef enum { ATTR_ABSENT, ATTR_OK, ATTR_WRONG } AttrRead;

// Interns the keys the build looks attributes up by; call once per VM, after it starts.
void uv_bind_keys(void);

// The one string label of a :button, :menu-item, :action or :bar: Janet's only child, Luau's
// `label`.
AttrRead uv_node_label(const Node *node, UiBytes *out);
// The parts of a :text's line, which are run together: Janet's children, Luau's one `text`. A
// part that is nil is ATTR_ABSENT and skipped.
int32_t uv_text_part_count(const Node *node);
AttrRead uv_text_part(const Node *node, int32_t index, UiBytes *out);
// Whether the node's child `index` is nil, and so skipped.
bool uv_child_is_nil(const Node *node, int32_t index);

// Reads `value` as a node; false, with `why`, when it is not one.
bool uv_node(UiValue value, Node *node, const char **why);
// The tag of a value that has one, as a node does.
bool uv_tag_of(UiValue value, UiBytes *tag);
// What kind of value this is, for a note on why it is not a node.
const char *uv_type_name(UiValue value);

#endif
