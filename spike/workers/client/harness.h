#ifndef MORK_CLIENT_HARNESS_H
#define MORK_CLIENT_HARNESS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "mork_core.h"

/* What the checks and the bench share: the client's side of the memory contract. It sizes and
   allocates the process block and each session block from the core's footprints, guards the
   session block on both sides, and gives it up only once the core says Closed. */

#define GUARD_BYTES 4096
#define GUARD_PATTERN 0xCD

typedef struct Harness {
    MorkCore *core;
    void *process_block;
    size_t process_bytes;

    /* The session block with a guard zone on each side; `session` is the lent part. */
    void *session_allocation;
    size_t session_allocation_bytes;
    void *session;
    size_t session_bytes;
    MorkSessionSpec spec;
} Harness;

/* Starts the core with `workers` threads. Returns false when the core refuses. */
bool harness_start(Harness *harness, unsigned workers);
void harness_stop(Harness *harness);

/* Sizes, lends and freezes a session block for `spec`. */
bool harness_open(Harness *harness, MorkSessionSpec spec);

/* Disconnects, pumps until the core reports Closed, checks the guards and frees the block.
   Returns the nanoseconds from the disconnect to Closed. */
uint64_t harness_close(Harness *harness);

/* Pumps once and returns the view. */
const MorkView *harness_pump(Harness *harness);

#endif
