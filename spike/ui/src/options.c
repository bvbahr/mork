#include "options.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// A shot needs a few frames before the window is laid out, and a click needs three more to
// move the pointer, press and release, since ImGui takes one input change per frame. The default
// is far longer: the script thread starts and draws at its own pace, and headless frames are short.
enum { DEFAULT_SHOT_FRAMES = 300, MIN_SHOT_FRAMES = 3, MIN_CLICK_FRAMES = 8 };

static bool usage(void) {
    fprintf(stderr, "usage: ui-spike [--script <main.janet>] [--stats] [--shot <out.png> [--frames <n> | --seconds <s>] [--click <button id>]]\n");
    return false;
}

bool options_parse(int argc, char **argv, Options *options) {
    *options = (Options){.script_path = "ui/main.janet", .frames = DEFAULT_SHOT_FRAMES};
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--stats") == 0) {
            options->stats = true;
            continue;
        }
        if (i + 1 >= argc) return usage();
        const char *flag = argv[i];
        const char *value = argv[++i];
        if (strcmp(flag, "--script") == 0) {
            options->script_path = value;
        } else if (strcmp(flag, "--shot") == 0) {
            options->shot_path = value;
        } else if (strcmp(flag, "--click") == 0) {
            options->click_id = value;
        } else if (strcmp(flag, "--frames") == 0) {
            options->frames = atoi(value);
        } else if (strcmp(flag, "--seconds") == 0) {
            options->seconds = atof(value);
        } else {
            return usage();
        }
    }
    bool shot = options->shot_path != NULL;
    if (options->click_id && !shot) return usage();
    int min_frames = options->click_id ? MIN_CLICK_FRAMES : MIN_SHOT_FRAMES;
    if (shot && options->frames < min_frames) {
        fprintf(stderr, "a shot needs at least %d frames\n", min_frames);
        return false;
    }
    return true;
}
