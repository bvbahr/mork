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
// A malformed node is drawn as a red line saying why, and its siblings still draw.

typedef void (*UiIntentSink)(Janet intent, void *user);

typedef struct UiWalk {
    UiIntentSink emit;  // called the frame a button is clicked, with its :on-click value
    void *user;
    // An item id to find on screen, for injected input; NULL for none.
    const char *locate_id;
    bool located;
    float located_x, located_y;  // the item's centre in screen pixels
} UiWalk;

// Draws `tree`, which must stay reachable to the Janet GC until this returns.
void ui_tree_draw(Janet tree, UiWalk *walk);

#endif
