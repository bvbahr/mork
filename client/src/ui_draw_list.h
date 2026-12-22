#ifndef MORK_CLIENT_UI_DRAW_LIST_H
#define MORK_CLIENT_UI_DRAW_LIST_H

#include <stdint.h>

#include "mork_core.h"

/* One script frame's UI as plain C data: what the script's thread hands the main thread, which
   draws it without touching the script (D-XWZZ4ZLC54CTEBWR). Its size is fixed, so building one is
   bounded whatever the script's tree, and so is drawing it. */

/* Nodes visited per tree, a subtree shared N times counting N times, and how deep they nest. */
constexpr int UI_LIST_MAX_NODES = 1024;
constexpr int UI_LIST_MAX_DEPTH = 24;
/* Windows per frame, which is also every window Dear ImGui is ever shown: they are slots. */
constexpr int UI_LIST_MAX_WINDOWS = 4;
/* Text bytes per frame, and the most of it one title, label or line takes. */
constexpr int UI_LIST_MAX_TEXT = 16 * 1024;
constexpr int UI_LIST_MAX_TITLE = 64;
/* A toggle keeps the key, tool words (or missing id) and translated template. */
constexpr int UI_LIST_MAX_LABEL = (MORK_KEY_NAME_BYTES - 1) + 2 * (MORK_TEXT_BYTES - 1);
constexpr int UI_LIST_MAX_LINE = 1024;
/* The largest size or offset, in pixels, either way. */
constexpr int UI_LIST_MAX_EXTENT = 4096;
/* Room for the most a node adds: its own command, the one that ends it, the one that places it in
   a row and a note on its children. The build checks every command against it all the same, and
   cuts the list where it is full, its open windows and groups still ended. */
constexpr int UI_LIST_MAX_CMDS = 4 * UI_LIST_MAX_NODES;

typedef enum : uint8_t {
    UI_DRAW_WINDOW, /* begins window `slot`; `end` indexes its end */
    UI_DRAW_WINDOW_END,
    UI_DRAW_TEXT,   /* its text, wrapped at `w` pixels when UI_DRAW_WRAP */
    UI_DRAW_BUTTON, /* a button keyed `id`; a click asks for `intent` */
    UI_DRAW_BAD,    /* a note on why a node could not be drawn */
    UI_DRAW_SAME_LINE,
    UI_DRAW_GROUP,  /* what follows, to its end, is one item */
    UI_DRAW_GROUP_END,
    UI_DRAW_SEPARATOR,
    UI_DRAW_SPACE,  /* `h` pixels of nothing, or the look's when UI_DRAW_LOOKS_HEIGHT */
    UI_DRAW_TOGGLE, /* a toggle keyed `id`, on when UI_DRAW_ON; a press asks for `intent` */
} UiDrawOp;

enum : uint8_t {
    UI_DRAW_DISABLED = 1 << 0, /* button or toggle: greyed out, and asks for nothing */
    UI_DRAW_WRAP = 1 << 1,
    UI_DRAW_LOOKS_HEIGHT = 1 << 2,
    UI_DRAW_ON = 1 << 3,
};

/* What the client is asked to do: the verbs a node's onClick may name. */
typedef enum : uint8_t {
    UI_INTENT_NONE,
    UI_INTENT_RETRY, /* join the server again */
    UI_INTENT_QUIT,
    UI_INTENT_TRUST, /* trust the server's key, and join */
    UI_INTENT_LEAVE,   /* do not trust it */
    UI_INTENT_KNOWN_SERVER, /* show what the known servers say of the server whose key changed */
    UI_INTENT_FORGET,       /* forget the key trusted at its address */
    UI_INTENT_BACK,         /* from the known server to the screen of its changed key */
    UI_INTENT_TOOL,         /* switch the devtools' `tool` on or off */
    UI_INTENT_VIEW_SETTINGS, /* choose the offer at `choice` of the view setting `setting` */
} UiIntent;

constexpr int UI_INTENTS = UI_INTENT_VIEW_SETTINGS + 1;
/* The verb that names each intent; nullptr for UI_INTENT_NONE. Defined with the tree's build,
   which reads them. */
extern const char *const UI_INTENT_VERBS[UI_INTENTS];

/* The panel the player has open as they play, at most one at a time (panels.h). */
typedef enum : uint8_t {
    PANEL_NONE,
    PANEL_DEVTOOLS,
    PANEL_VIEW_SETTINGS,
} Panel;

/* What a control asks of the client: an intent; for UI_INTENT_TOOL the tool, by its place in the view model's
   list of them; and for UI_INTENT_VIEW_SETTINGS the setting (MorkViewSetting) and the offer's place in the view
   model's list of them. Each is 0 for any other intent. */
typedef struct UiAsk {
    UiIntent intent;
    uint8_t tool;
    uint8_t setting, choice;
} UiAsk;

typedef struct UiDrawCmd {
    UiDrawOp op;
    uint8_t slot;
    uint8_t flags;
    UiIntent intent;
    uint8_t tool;
    uint8_t setting, choice;
    /* Its text: an offset into UiDrawList.text, and a length. A title or label never holds a NUL
       or "##", which Dear ImGui would read as an id. */
    uint32_t text;
    uint32_t length;
    uint32_t end;
    float w, h;
    uint64_t id;
} UiDrawCmd;

enum : uint8_t {
    UI_WINDOW_PLACED = 1 << 0, /* at `anchor` of the screen, plus `offset`; else cascaded */
    UI_WINDOW_SIZED = 1 << 1,  /* `size`, a side of 0 fitted to the contents; else all fitted */
};

typedef struct UiWindowPlacement {
    uint8_t flags;
    float anchor[2], offset[2], size[2];
} UiWindowPlacement;

typedef enum : uint8_t {
    UI_CUT_NONE,
    UI_CUT_NODES, /* the walk stopped at UI_LIST_MAX_NODES */
    UI_CUT_TEXT,  /* and at UI_LIST_MAX_TEXT */
    UI_CUT_CMDS,  /* and at UI_LIST_MAX_CMDS */
} UiCut;

typedef struct UiDrawList {
    /* Counts the lists the script's thread published; 0 for none yet. */
    uint64_t seq;
    /* The revision of the view model it shows. */
    uint64_t revision;
    /* The panel open in the view model this list was built for. */
    Panel panel;
    uint32_t cmd_count;
    uint32_t text_used;
    /* The list holds the tree's beginning only. */
    UiCut cut;
    UiWindowPlacement windows[UI_LIST_MAX_WINDOWS];
    UiDrawCmd cmds[UI_LIST_MAX_CMDS];
    char text[UI_LIST_MAX_TEXT];
} UiDrawList;

#endif
