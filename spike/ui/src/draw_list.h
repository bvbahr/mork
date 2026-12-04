#ifndef DRAW_LIST_H
#define DRAW_LIST_H

#include <stdint.h>

// One script frame's UI as plain C data: what the script thread hands the render thread, which
// draws it without touching Janet. Its size is fixed, so building one is bounded whatever the
// script's tree, and the render thread's cost per frame is bounded by these budgets too.

enum {
    // Nodes and children visited per tree; a subtree shared N times costs N visits.
    DRAW_LIST_MAX_NODES = 2048,
    DRAW_LIST_MAX_DEPTH = 32,
    // Windows per frame, which is also every window ImGui is ever shown: they are slots.
    DRAW_LIST_MAX_WINDOWS = 8,
    // Text bytes per frame: titles, labels, texts and bad-node notes.
    DRAW_LIST_MAX_TEXT = 64 * 1024,
    DRAW_LIST_MAX_TITLE = 64,
    DRAW_LIST_MAX_LABEL = 128,
    // Every visited node yields at most one command, and a window one more to end it.
    DRAW_LIST_MAX_CMDS = DRAW_LIST_MAX_NODES + DRAW_LIST_MAX_WINDOWS,
};

typedef enum {
    DRAW_WINDOW,      // begins a window; `slot` names it, `end` indexes its DRAW_WINDOW_END
    DRAW_WINDOW_END,
    DRAW_TEXT,        // one line of text
    DRAW_BUTTON,      // a button with a label; `id` reports its click
    DRAW_BAD,         // a note, in red, on why a node could not be drawn
} DrawOp;

typedef enum {
    DRAW_CUT_NONE,
    DRAW_CUT_NODES,   // the walk stopped at DRAW_LIST_MAX_NODES
    DRAW_CUT_TEXT,    // the walk stopped at DRAW_LIST_MAX_TEXT
} DrawCut;

typedef struct DrawCmd {
    uint8_t op;
    uint8_t slot;
    uint32_t text;    // offset of the command's text in DrawList.text
    uint32_t length;  // its length in bytes; a title or label never holds "##" nor ends in '#'
    uint32_t end;
    uint64_t id;
} DrawCmd;

typedef struct DrawList {
    uint64_t seq;          // counts the lists a script thread published; 0 for none yet
    int64_t published_ns;  // when it was published, on clock_wall_ns
    uint32_t cmd_count;
    uint32_t text_used;
    uint8_t cut;      // DrawCut: the list holds the tree's beginning only
    DrawCmd cmds[DRAW_LIST_MAX_CMDS];
    char text[DRAW_LIST_MAX_TEXT];
} DrawList;

#endif
