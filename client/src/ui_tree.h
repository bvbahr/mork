#ifndef MORK_CLIENT_UI_TREE_H
#define MORK_CLIENT_UI_TREE_H

#include <stdint.h>

#include "lua.h"
#include "ui_draw_list.h"
#include "ui_view_model.h"

/* Reads a UI script's tree into a draw list. A tree is a node, a list of nodes, or false for
   nothing on screen; content/ui/types.luau spells it out. A node is a table
       {tag = "button", id = "quit", label = "Quit", onClick = {verb = "quit"}}
   whose attributes are its own fields; a container's `children` is a list in which nil and false
   are skipped, so that a script can write `cond and node`. Tags, with their attributes:
       window     title, id, anchor {x, y} (fractions of the screen), offset {x, y}, size {w, h}
       text       text, wrap (pixels)
       button     label, id, onClick (an intent: {verb = V}, V one of UI_INTENT_VERBS), disabled
       toggle     label, id, on, onClick, disabled
       row        children side by side
       separator
       space      height
   A number out of its range is clamped into it. A malformed node, or one past what the list holds,
   is drawn as a note saying why, and its siblings still draw. The intent of verb "tool" names its
   tool too, {verb = "tool", tool = ID}, ID the id of one of the devtools the view model lists. The
   walk stops at the list's budgets, so a deep, wide or shared tree costs at most those.

   The build only reads, raw, so no script code runs in it; what it reads lies in the tree, which
   the caller holds. Naming a field can allocate in the script's memory, so the caller builds inside
   a protected call. Titles and labels are cut at a NUL and stripped of "##"; ids are made by C. */

/* What a window keyed by its id or title is shown as, kept across builds so it keeps its place. */
typedef struct UiWindowSlot {
    uint64_t key;
    /* The last build that used it; 0 when never used. */
    uint64_t build;
} UiWindowSlot;

/* A power of two at least twice the most buttons a list holds. */
constexpr int UI_TREE_ID_SLOTS = 2 * 1024;

typedef struct UiTreeId {
    uint64_t id;
    /* The build that holds it; older entries are empty. */
    uint64_t build;
} UiTreeId;

/* What one script's builds share. Zeroed before the first. */
typedef struct UiTreeBuilder {
    uint64_t build;
    UiWindowSlot windows[UI_LIST_MAX_WINDOWS];
    /* The buttons' and toggles' ids of the current build, which must differ. */
    UiTreeId ids[UI_TREE_ID_SLOTS];
} UiTreeBuilder;

/* The tags the build draws, which content/ui/types.luau must name alike. */
constexpr int UI_NODE_KINDS = 7;
extern const char *const UI_NODE_TAGS[UI_NODE_KINDS];

/* Builds the tree at stack index `tree` of `L` into `out`; a tool's intent names one of `view`'s devtools'
   tools. */
void ui_tree_build(UiTreeBuilder *builder, lua_State *L, int tree, const UiViewModel *view, UiDrawList *out);
#endif
