#ifndef UI_TREE_H
#define UI_TREE_H

#include <stdbool.h>
#include <stdint.h>

#include "draw_list.h"
#include "janet.h"

// Reads a UI script's tree into a draw list. A node is a tuple
//     [tag attrs? child...]
// where tag is a keyword, attrs an optional struct, and each child a node, a string (text) or
// nil (skipped, so scripts can use `when`). Tags:
//     [:window {:title "T" :id :inv} child...]          :id optional; the title keys it otherwise
//     [:text "a" "b"]                                   strings shown as one line
//     [:button {:id :drop :on-click intent} "Label"]    :id optional; the node's path keys it otherwise
// A malformed node is drawn as a red line saying why, and its siblings still draw. The walk stops
// at the draw list's budgets, so a deep, wide or shared tree costs at most those.
//
// Titles and labels are cut at a NUL, stripped of "##", cut to length and given a placeholder
// when empty: ImGui reads all of those as ids. ImGui ids are made by C (node_id.h).
//
// The build never allocates in Janet: running out of script memory there would leave the list
// half-made. Clicks come back later by button id and are matched against the last built tree.

// A power of two at least twice the most buttons a list can hold.
enum { UI_TREE_TARGET_SLOTS = 4096 };

typedef struct UiTarget {
    uint64_t id;
    uint64_t build;   // the build that wrote it; older entries are empty
    Janet on_click;
} UiTarget;

typedef struct UiWindowSlot {
    uint64_t key;
    uint64_t build;   // the last build that used it; 0 when never used
} UiWindowSlot;

// What one script's builds share across frames. Zero-initialised before the first build.
typedef struct UiTreeBuilder {
    uint64_t build;
    UiWindowSlot windows[DRAW_LIST_MAX_WINDOWS];
    UiTarget targets[UI_TREE_TARGET_SLOTS];  // the last tree's buttons, by id
} UiTreeBuilder;

// Interns the keywords the build looks attributes up by; call once per VM, after it starts.
void ui_tree_bind_keys(void);

// Builds `tree` into `out`. The tree must stay reachable to the Janet GC until the next build,
// for the click targets point into it.
void ui_tree_build(UiTreeBuilder *builder, Janet tree, DrawList *out);

// Drops the click targets, for a tree that is gone with its VM. Window slots stay, so windows
// keep their places across a reload.
void ui_tree_forget_targets(UiTreeBuilder *builder);

// The :on-click value of the last built tree's button `id`; false when there is no such button
// or it has no :on-click.
bool ui_tree_target(const UiTreeBuilder *builder, uint64_t id, Janet *on_click);

#endif
