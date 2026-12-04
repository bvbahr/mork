#ifndef UI_TREE_H
#define UI_TREE_H

#include <stdbool.h>

#include "janet.h"

// Turns a UI script's tree into Dear ImGui calls. A node is a tuple
//     [tag attrs? child...]
// where tag is a keyword, attrs an optional struct, and each child a node, a string (text) or
// nil (skipped, so scripts can use `when`). Tags:
//     [:window {:title "T"} child...]
//     [:text "a" "b"]                                    strings shown as one line
//     [:button {:id :drop :on-click intent} "Label"]     on-click is emitted as given
// A malformed node, or one nested deeper than UI_TREE_MAX_DEPTH, is drawn as a red line saying
// why, and its siblings still draw.
//
// The walk never allocates in Janet: running out of script memory there would unwind through
// ImGui mid-window. Intents are collected and formatted afterwards.

enum { UI_TREE_MAX_DEPTH = 32, UI_TREE_MAX_INTENTS = 16 };

typedef struct UiWalk {
    // The :on-click values of buttons clicked this frame, in tree order; reachable from the tree.
    Janet intents[UI_TREE_MAX_INTENTS];
    int intent_count;
    int intents_dropped;
    // An item id to find on screen, for injected input; NULL for none.
    const char *locate_id;
    bool located;
    float located_x, located_y;  // the item's centre in screen pixels
} UiWalk;

// Interns the keywords the walk looks attributes up by; call once per VM, after it starts.
void ui_tree_bind_keys(void);

// Draws `tree`, which must stay reachable to the Janet GC until the intents are consumed.
void ui_tree_draw(Janet tree, UiWalk *walk);

#endif
