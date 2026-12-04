#ifndef UI_TREE_H
#define UI_TREE_H

#include <stdbool.h>
#include <stdint.h>

#include "draw_list.h"
#include "ui_value.h"

// Reads a UI script's tree into a draw list. The tree is the same for every script language, as
// spelled by its host (ui_value.h). In Janet a node is a tuple
//     [tag attrs? child...]
// where tag is a keyword, attrs an optional struct, and each child a node, a string (a line of
// text) or nil (skipped, so scripts can use `when`). In Luau a node is a table
//     {tag = "name", attr = ..., children = {child...}}
// with camelCase attributes, a child skipped when nil or false, and a leaf's text as its `text`
// or `label` rather than as a child. The tags and attributes below are written as Janet spells them. Tags, with their attributes:
//     :window    :title (string) :id :anchor [x y] :offset [x y] :size [w h] :bare
//                :fill [w h]   sized as fractions of the screen
//     :row       :gap          children side by side
//     :column                  children one under another, as one item
//     :grid      :columns :id  children fill the cells, row by row
//     :child     :id :size [w h] :border   a scroll region; a side left at 0 fits its contents
//     :panes     :id :footer; its children are :panes, side by side with splitters between,
//                as tall as the window allows less its :footer (a node or a sequence of them),
//                which lies under them
//     :pane      :id :weight   its share of the width; it scrolls down on its own
//     :separator, :space :size [w h]
//     :text      :color        its strings as one line
//     :bar       :value (0-1) :color :size [w h]; one string drawn centred over it. With
//                :duration and :elapsed (seconds, as the view model was made) it fills as time
//                passes
//     :button    :id :on-click :disabled :tooltip :menu; one string label
//     :action    :id :on-click :detail (string) :disabled :tooltip; one string label: a row,
//                as wide as what holds it, with its detail at the right
//     :input     :id :hint (string) :width :on-change; a line the player types into
//     :slot      :id :size :label :color :count :meter (0-1) :selected :dimmed
//                :on-click :on-double-click :drag :on-drop :tooltip :menu :stack :footprint [w h]
//     :menu-item :id :on-click; one string label; inside a :menu
//     :item-grid :id :width :height (cells) :cell (pixels) :on-drop; its children are :items
//     :item      :id :x :y :w :h :rotated, and a slot's look and events; only in an :item-grid
//     :pile      :id :width :capacity (rows) :note (string, in its free row) :on-drop; its
//                children are :entry rows
//     :entry     a slot's look and events, as a row; only in a :pile
// A colour is [r g b] or [r g b a] in 0-255. A :tooltip or :menu is a node or a sequence of nodes.
// An item's :id is a keyword or string; without one its path in the tree keys it. A :stack is
// {:kind :k :limit n :pile m}: what joins what, and how much a stack and a pile row hold; an item
// without one is unique. The render thread judges a drag with these, never asking the script.
//
// The values a node carries for its events stay in the tree: :on-click and :on-double-click are
// emitted as they are when the node is clicked; :on-drop is a function the script thread calls
// with the :drag value of what was dropped onto it, and what it returns is emitted. A function of
// two arguments also gets where: {:count n}, plus :x :y :rotated in an :item-grid. :on-change is
// called with the input's text whenever the player changes it.
//
// A number out of its range is clamped into it, as a slider would. A malformed node, one with an
// attribute of the wrong type or a number that is not finite, is drawn as a red line saying why,
// and its siblings still draw; so is one past a count the draw list caps, such as tables inside
// one another or :input nodes. The walk stops at the draw list's budgets, so a deep, wide or
// shared tree costs at most those.
//
// Titles and labels are cut at a NUL, stripped of "##", cut to length and given a placeholder
// when empty: ImGui reads all of those as ids. ImGui ids are made by C (node_id.h).
//
// A host that allocates in the script's memory while it builds (Luau, for the values it keeps)
// runs the build in a protected call, and a refused allocation discards the half-made list.
// Events come back later by node id and are matched against the last built tree.

// A power of two at least twice the most interactive nodes a list can hold.
enum { UI_TREE_TARGET_SLOTS = 2 * 4096 };

// An interactive node of the last tree, with what its events act on as the build found it: a
// reference to each, not a copy. A script that replaces the node's attributes afterwards does not
// change what its events do, but one that mutates an intent table or a handler's captured state
// still changes what a click emits.
typedef struct UiTarget {
    uint64_t id;
    uint64_t build;   // the build that wrote it; older entries are empty
    UiKept on_click, on_double_click, drag, on_drop, on_change;
} UiTarget;

typedef struct UiWindowSlot {
    uint64_t key;
    uint64_t build;   // the last build that used it; 0 when never used
} UiWindowSlot;

// What one script's builds share across frames. Zero-initialised before the first build.
typedef struct UiTreeBuilder {
    uint64_t build;
    UiWindowSlot windows[DRAW_LIST_MAX_WINDOWS];
    UiTarget targets[UI_TREE_TARGET_SLOTS];  // the last tree's interactive nodes, by id
} UiTreeBuilder;

// Builds `tree` into `out`, and drops the last build's targets. What the targets hold must stay
// reachable to the script's GC until the next build: the host keeps the tree, and for a host
// whose kept values lie outside it, those too (see uv_keep).
void ui_tree_build(UiTreeBuilder *builder, UiValue tree, DrawList *out);

// Drops the targets, for a tree that is gone with its VM. Window slots stay, so windows keep
// their places across a reload.
void ui_tree_forget_targets(UiTreeBuilder *builder);

// The last built tree's interactive node `id`, or NULL.
const UiTarget *ui_tree_target(const UiTreeBuilder *builder, uint64_t id);

#endif
