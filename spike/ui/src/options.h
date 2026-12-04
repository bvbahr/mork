#ifndef OPTIONS_H
#define OPTIONS_H

#include <stdbool.h>

// What a shot does with the pointer, on items named by their :id keyword, or on a cell of an
// item grid as `grid:x:y`.
typedef enum {
    GESTURE_NONE,
    GESTURE_CLICK,   // --click a
    GESTURE_HOVER,   // --hover a: rest over it
    GESTURE_MENU,    // --menu a: right-click it
    GESTURE_DRAG,    // --drag a,b: press on a and hold over b
    GESTURE_DROP,    // --drop a,b: drag a onto b and let go
    GESTURE_DOUBLE_CLICK,  // --double-click a
    GESTURE_TYPE,    // --type a,text: click a and type the text
    GESTURE_KEYS,    // --keys k,k...: press the keys in turn: tab, up, down, left, right, enter, space
} GestureKind;

enum { GESTURE_MAX_KEYS = 12 };

typedef struct Gesture {
    GestureKind kind;
    const char *from;        // the item; for --keys, the keys
    const char *to;          // the second item, for a drag or a drop; the text, for --type
    bool half;               // --half: Shift is held as the drag starts
    bool rotate;             // --rotate: R is pressed during the drag
} Gesture;

typedef struct Options {
    const char *script_path; // the panel's script: the inventory, or any UI under test
    const char *hud_path;    // an always-on HUD script; NULL for none
    const char *content_path; // the item kinds
    bool open_inventory;     // with a HUD, start with the panel shown; without one it always is
    const char *shot_path;   // where to save a screenshot before exiting; NULL to run until closed
    bool headless;           // a shot drawn offscreen on a hardware GPU, with no window
    Gesture gesture;         // during a shot
    int frames;              // frames a shot draws at least before it is taken
    double seconds;          // if above 0, how long after start a shot waits, unless SIGUSR1 asks
                             // for it sooner: a check that waits on the client's log asks once it
                             // has seen what it waits for, and gives this as the bound
    bool stats;              // print frame timings at exit
} Options;

// Parses the command line, printing usage and returning false when it is wrong. It may split
// the strings of `argv` in place.
bool options_parse(int argc, char **argv, Options *options);

#endif
