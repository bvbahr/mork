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

/* Shuts the core down, with a session open and jobs in flight if need be, and takes back the
   session block; the process block stays allocated so the core can be asked what it now says. */
void harness_shutdown(Harness *harness);

/* Shuts down if that has not happened, and frees every block. */
void harness_stop(Harness *harness);

/* Sizes, lends and freezes a session block for `spec`. */
bool harness_open(Harness *harness, MorkSessionSpec spec);

/* Disconnects, pumps until the core reports Closed, checks the guards and frees the block.
   Returns the nanoseconds from the disconnect to Closed. */
uint64_t harness_close(Harness *harness);

/* Pumps once and returns the view. */
const MorkView *harness_pump(Harness *harness);

#define HARNESS_ANY_SLOT UINT32_MAX

/* Spins until `slot`, or with HARNESS_ANY_SLOT some slot, is being written. False when the
   window was missed: the slot finished between two looks, or nothing started within two
   seconds. A loaded host or a small `work` makes that likely, so callers retry. */
bool harness_await_writing(const Harness *harness, uint32_t slot);

/* The first key from `first` whose output for `kind` takes at least `bytes`: long enough to
   be caught in the middle of a write. */
uint64_t harness_long_key(MorkKind kind, uint32_t bytes, uint64_t first);

#endif
