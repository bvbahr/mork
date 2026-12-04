#ifndef OPTIONS_H
#define OPTIONS_H

#include <stdbool.h>

typedef struct Options {
    const char *script_path;
    const char *shot_path;   // where to save a screenshot before exiting; NULL to run until closed
    const char *click_id;    // a button to click during a shot; NULL for none
    int frames;              // frames a shot draws before it is taken
    bool stats;              // print frame timings: at exit, and every stats window while running
} Options;

// Parses the command line, printing usage and returning false when it is wrong.
bool options_parse(int argc, char **argv, Options *options);

#endif
