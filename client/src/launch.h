#ifndef MORK_CLIENT_LAUNCH_H
#define MORK_CLIENT_LAUNCH_H

#include <stdbool.h>
#include <stdint.h>

#include "mork_core.h"

/* What both clients do before the first frame: read the command line, install the crash log, and
   give the core the block it lives in. */

typedef struct Options {
    const char *address;
    /* Where fatal signals and core panics leave their report; NULL for nowhere. */
    const char *crash_log;
    /* Written by the windowed client once the visit is done; NULL for none. */
    const char *shot_path;
    uint64_t ticks;
    uint32_t latency_ms;
    uint32_t loss_permille;
    uint64_t seed;
    /* Crashes on purpose, to show the crash log. */
    bool crash_test;
} Options;

/* Returns false, after saying why on stderr, when the command line is not usable. */
bool options_parse(Options *options, int argc, char **argv, const char *default_crash_log);

typedef struct Host {
    void *block;
    MorkCore *core;
} Host;

/* Installs the crash log when the options name one, and starts the core. False on refusal. */
bool host_open(Host *host, const Options *options);
/* Stops the core and frees its block. Safe on a host that did not open. */
void host_close(Host *host);

#endif
