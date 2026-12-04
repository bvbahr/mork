#include "options.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "script_host.h"

// A shot needs a few frames before the window is laid out, and a gesture a dozen more, since
// ImGui takes one input change per frame. The default is far longer: the script thread starts
// and draws at its own pace, and headless frames are short.
enum { DEFAULT_SHOT_FRAMES = 300, MIN_SHOT_FRAMES = 3, MIN_GESTURE_FRAMES = 24 };

static bool usage(void) {
    fprintf(stderr, "usage: ui-spike [--script <panel." SCRIPT_HOST_EXTENSION ">] [--hud <hud." SCRIPT_HOST_EXTENSION
                    " [--open-inventory]] [--stats]\n"
                    "                [--content <items.json>]\n"
                    "                [--shot <out.png> [--headless] [--frames <n> | --seconds <s>]\n"
                    "                 [--click <id> | --hover <id> | --menu <id> | --drag <id>,<id> | --drop <id>,<id>\n"
                    "                  | --double-click <id> | --type <id>,<text> | --keys <key>,<key>...]\n"
                    "                 [--half] [--rotate]]\n"
                    "a <key> is tab, up, down, left, right, enter or space\n"
                    "an <id> is a node's :id keyword, or <grid>:<x>:<y> for a cell of an item grid\n"
                    "--headless draws on a hardware GPU with no window; with none, it exits with status 3\n"
                    "SIGUSR1 takes the shot before --seconds have passed, once --frames are drawn\n");
    return false;
}

// How a gesture's value reads: one item, two split at the first comma, or a list kept whole.
typedef enum { VALUE_ONE, VALUE_PAIR, VALUE_LIST } ValueShape;

static const struct {
    const char *flag;
    GestureKind kind;
    ValueShape shape;
} gestures[] = {
    {"--click", GESTURE_CLICK, VALUE_ONE},
    {"--hover", GESTURE_HOVER, VALUE_ONE},
    {"--menu", GESTURE_MENU, VALUE_ONE},
    {"--drag", GESTURE_DRAG, VALUE_PAIR},
    {"--drop", GESTURE_DROP, VALUE_PAIR},
    {"--double-click", GESTURE_DOUBLE_CLICK, VALUE_ONE},
    {"--type", GESTURE_TYPE, VALUE_PAIR},
    {"--keys", GESTURE_KEYS, VALUE_LIST},
};

// Reads a gesture flag; false when `flag` is none, or its value is malformed.
static bool parse_gesture(const char *flag, char *value, Gesture *gesture) {
    for (size_t g = 0; g < sizeof gestures / sizeof gestures[0]; g++) {
        if (strcmp(flag, gestures[g].flag) != 0) continue;
        char *comma = gestures[g].shape == VALUE_LIST ? NULL : strchr(value, ',');
        if ((comma != NULL) != (gestures[g].shape == VALUE_PAIR) || gesture->kind != GESTURE_NONE) return false;
        if (comma) *comma = '\0';
        *gesture = (Gesture){.kind = gestures[g].kind, .from = value, .to = comma ? comma + 1 : NULL};
        return true;
    }
    return false;
}

bool options_parse(int argc, char **argv, Options *options) {
    *options = (Options){.script_path = "ui/main." SCRIPT_HOST_EXTENSION, .content_path = "ui/content/items.json",
                         .frames = DEFAULT_SHOT_FRAMES};
    bool half = false, rotate = false;
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--stats") == 0) {
            options->stats = true;
            continue;
        }
        if (strcmp(argv[i], "--headless") == 0) {
            options->headless = true;
            continue;
        }
        if (strcmp(argv[i], "--open-inventory") == 0) {
            options->open_inventory = true;
            continue;
        }
        // How a drag is made; the gesture itself may come before or after.
        if (strcmp(argv[i], "--half") == 0) {
            half = true;
            continue;
        }
        if (strcmp(argv[i], "--rotate") == 0) {
            rotate = true;
            continue;
        }
        if (i + 1 >= argc) return usage();
        const char *flag = argv[i];
        char *value = argv[++i];
        if (strcmp(flag, "--script") == 0) {
            options->script_path = value;
        } else if (strcmp(flag, "--hud") == 0) {
            options->hud_path = value;
        } else if (strcmp(flag, "--content") == 0) {
            options->content_path = value;
        } else if (strcmp(flag, "--shot") == 0) {
            options->shot_path = value;
        } else if (strcmp(flag, "--frames") == 0) {
            options->frames = atoi(value);
        } else if (strcmp(flag, "--seconds") == 0) {
            options->seconds = atof(value);
        } else if (!parse_gesture(flag, value, &options->gesture)) {
            return usage();
        }
    }
    bool shot = options->shot_path != NULL;
    bool gesture = options->gesture.kind != GESTURE_NONE;
    bool dragging = options->gesture.kind == GESTURE_DRAG || options->gesture.kind == GESTURE_DROP;
    // A run with no window has no player, so it must end by itself.
    if ((gesture && !shot) || (options->headless && !shot) || ((half || rotate) && !dragging)) return usage();
    options->gesture.half = half;
    options->gesture.rotate = rotate;
    int min_frames = gesture ? MIN_GESTURE_FRAMES : MIN_SHOT_FRAMES;
    if (shot && options->frames < min_frames) {
        fprintf(stderr, "a shot needs at least %d frames\n", min_frames);
        return false;
    }
    return true;
}
