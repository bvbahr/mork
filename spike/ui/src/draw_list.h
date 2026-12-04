#ifndef DRAW_LIST_H
#define DRAW_LIST_H

#include <stdbool.h>
#include <stdint.h>

// One script frame's UI as plain C data: what the script thread hands the render thread, which
// draws it without touching Janet. Its size is fixed, so building one is bounded whatever the
// script's tree, and the render thread's cost per frame is bounded by these budgets too.

enum {
    // Nodes and children visited per tree; a subtree shared N times costs N visits, and so does
    // a :tooltip or :menu, drawn or not.
    DRAW_LIST_MAX_NODES = 4096,
    DRAW_LIST_MAX_DEPTH = 32,
    // Windows per frame, which is also every window ImGui is ever shown: they are slots.
    DRAW_LIST_MAX_WINDOWS = 8,
    // Text bytes per frame: titles, labels, texts and bad-node notes.
    DRAW_LIST_MAX_TEXT = 64 * 1024,
    DRAW_LIST_MAX_TITLE = 64,
    DRAW_LIST_MAX_LABEL = 128,
    DRAW_LIST_MAX_SLOT_LABEL = 16,
    DRAW_LIST_MAX_COLUMNS = 16,
    // Items with a place or a stack: grid items, piles, and slots that say how their item stacks.
    DRAW_LIST_MAX_ITEMS = 1024,
    // An item grid's sides, in cells, and its cells' side, in pixels.
    DRAW_LIST_MAX_GRID_SIDE = 16,
    DRAW_LIST_MIN_CELL = 16,
    DRAW_LIST_MAX_CELL = 96,
    // The largest :size, in pixels, either way.
    DRAW_LIST_MAX_EXTENT = 2048,
    // Every visited node adds at most three commands: its own, the one that ends it, and the
    // one that places it in a row or grid; one more places the node the budget then refuses.
    DRAW_LIST_MAX_CMDS = 3 * DRAW_LIST_MAX_NODES + 1,
};

typedef enum {
    DRAW_WINDOW,      // begins a window; `slot` names it and its placement, `end` indexes its end
    DRAW_WINDOW_END,
    DRAW_TEXT,        // one line of text, in `color` if DRAW_FLAG_COLOR
    DRAW_BUTTON,      // a button with a label; `id` reports its click
    DRAW_BAD,         // a note, in red, on why a node could not be drawn
    DRAW_SAME_LINE,   // puts the next item beside the last, `w` pixels apart (default when < 0)
    DRAW_GROUP,       // a column: what follows, to its end, is one item
    DRAW_GROUP_END,
    DRAW_GRID,        // a table of `value` columns keyed `id`; `end` indexes its end
    DRAW_GRID_CELL,   // moves to the grid's next cell
    DRAW_GRID_END,
    DRAW_CHILD,       // a scroll region keyed `id`, `w` by `h` (0 fills)
    DRAW_CHILD_END,
    DRAW_SEPARATOR,
    DRAW_SPACE,       // `w` by `h` of nothing
    DRAW_BAR,         // a bar filled to `amount` in `color`, `w` by `h`, with its text over it
    DRAW_SLOT,        // an item slot `w` square keyed `id`: its label, a `color` icon, a `value` count
                      // badge and an `amount` meter; flags say what it does
    DRAW_TOOLTIP,     // shown while the item before it is hovered; `end` indexes its end
    DRAW_TOOLTIP_END,
    DRAW_MENU,        // the context menu of the item keyed `id`; `end` indexes its end
    DRAW_MENU_END,
    DRAW_MENU_ITEM,   // a menu entry with a label; `id` reports its click
    DRAW_ITEM_GRID,   // cells `w` by `h`, `value` pixels square, keyed `id`; what follows to `end`
                      // is its items, each in a DRAW_ITEM
    DRAW_ITEM_GRID_END,
    DRAW_ITEM,        // an item in the grid: a slot's look over its footprint, its place in `item`
    DRAW_PILE,        // a pile pocket `w` by `h` keyed `id`: its label, a `color` icon, `value`
                      // of the stack in `item` against its pile limit
} DrawOp;

enum {
    DRAW_FLAG_COLOR = 1 << 0,      // text: `color` is set
    DRAW_FLAG_BORDER = 1 << 1,     // child: draw its border
    DRAW_FLAG_FILLED = 1 << 2,     // slot: holds an item
    DRAW_FLAG_SELECTED = 1 << 3,   // slot: drawn as selected
    DRAW_FLAG_DRAGGABLE = 1 << 4,  // slot: has a :drag payload
    DRAW_FLAG_DROPPABLE = 1 << 5,  // slot: has an :on-drop
    DRAW_FLAG_MENU = 1 << 6,       // slot or button: a DRAW_MENU follows
    DRAW_FLAG_METER = 1 << 7,      // slot: `amount` is set
    DRAW_FLAG_DISABLED = 1 << 8,   // button: greyed out, and reports no click
};

enum {
    DRAW_WINDOW_PLACED = 1 << 0,   // anchored to the screen rather than cascaded
    DRAW_WINDOW_SIZED = 1 << 1,    // a fixed size rather than fitted to its contents
    DRAW_WINDOW_BARE = 1 << 2,     // no title bar, frame or input: a HUD
};

typedef enum {
    DRAW_CUT_NONE,
    DRAW_CUT_NODES,   // the walk stopped at DRAW_LIST_MAX_NODES
    DRAW_CUT_TEXT,    // the walk stopped at DRAW_LIST_MAX_TEXT
} DrawCut;

typedef struct DrawCmd {
    uint8_t op;
    uint8_t slot;
    uint16_t flags;
    uint32_t text;    // offset of the command's text in DrawList.text
    uint32_t length;  // its length in bytes; a title or label never holds "##" nor ends in '#'
    uint32_t end;
    uint32_t color;   // RGBA, as ImGui packs it
    int32_t value;
    float w, h, amount;
    uint32_t item;    // 1 + its index in DrawList.items, or 0 for none
    uint64_t id;
} DrawCmd;

// Where an item lies and how it stacks, for what the render thread works out itself: whether a
// dragged item fits, blocks or merges where it is held.
typedef struct DrawItem {
    int8_t x, y;      // in a grid: its top-left cell
    int8_t w, h;      // its footprint upright, in cells
    bool rotated;     // lying turned a quarter
    uint64_t kind;    // its stack's kind, or 0 for a unique item
    int32_t limit;    // the most a stack of it holds in a grid or slot
    int32_t pile;     // and in a pile pocket
} DrawItem;

// Where a window goes: its pivot at `anchor` (fractions of the screen) plus `offset` pixels.
typedef struct DrawWindowPlacement {
    uint8_t flags;
    float anchor[2], offset[2], size[2];
} DrawWindowPlacement;

typedef struct DrawList {
    uint64_t seq;          // counts the lists a script thread published; 0 for none yet
    int64_t published_ns;  // when it was published, on clock_wall_ns
    uint32_t cmd_count;
    uint32_t text_used;
    uint32_t item_count;
    uint8_t cut;          // DrawCut: the list holds the tree's beginning only
    DrawWindowPlacement windows[DRAW_LIST_MAX_WINDOWS];  // by window slot
    DrawCmd cmds[DRAW_LIST_MAX_CMDS];
    DrawItem items[DRAW_LIST_MAX_ITEMS];
    char text[DRAW_LIST_MAX_TEXT];
} DrawList;

#endif
