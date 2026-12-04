/* Deliberate faults, to prove the sanitizer runs would see the real thing. Each must make its
   sanitizer report and exit nonzero; scripts/test.sh checks that they do.
   Usage: negative race|overrun|early-close
     race         reads a payload a worker is still writing (ThreadSanitizer: data race)
     overrun      the core writes one byte past the session block (AddressSanitizer: heap-buffer-overflow)
     early-close  the core reports Closed with workers still writing; the harness must notice
                  (any build; ThreadSanitizer may report the race first) */

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "harness.h"
#include "mork_core.h"
#include "platform.h"

#define HEAVY_WORK_ROUNDS 200000u
#define ATTEMPTS 10

#define WORKERS 2

/* Opens a session of `slots` slots whose dense chunks take many slow blocks, requests them
   all, and returns once a worker is writing each; false when the window was missed. With as
   many slots as workers the queue is empty by then. */
static bool open_mid_write(Harness *harness, unsigned slots, unsigned attempt)
{
    MorkSessionSpec spec = { .chunk_slots = slots, .mesh_slots = 0, .work_rounds = HEAVY_WORK_ROUNDS };
    if (!harness_open(harness, spec)) {
        fprintf(stderr, "negative: the session was refused\n");
        exit(2);
    }
    for (uint32_t slot = 0; slot < slots; slot++) {
        uint64_t key = harness_long_key(MorkKind_Chunk, CHUNK_CAPACITY, 100u * attempt + slot);
        if (mork_core_request(harness->core, slot, key) != MorkResult_Ok) {
            fprintf(stderr, "negative: the request was refused\n");
            exit(2);
        }
    }
    bool caught = true;
    for (uint32_t slot = 0; slot < slots; slot++) {
        caught = harness_await_writing(harness, slot) && caught;
    }
    return caught;
}

static int race(Harness *harness)
{
    for (unsigned attempt = 0; attempt < ATTEMPTS; attempt++) {
        if (!open_mid_write(harness, 1, attempt)) {
            harness_close(harness);
            continue;
        }
        sleep_us(500);
        const volatile uint8_t *payload = mork_core_debug_payload(harness->core, 0);
        uint8_t seen = payload[0];
        printf("read %u while the worker was writing\n", seen);
        harness_close(harness);
        return 0;
    }
    fprintf(stderr, "negative: never caught a worker mid-write in %d attempts\n", ATTEMPTS);
    return 3;
}

static int overrun(Harness *harness)
{
    MorkSessionSpec spec = { .chunk_slots = 1, .mesh_slots = 0, .work_rounds = 0 };
    if (!harness_open(harness, spec)) {
        return 1;
    }
    mork_core_debug_overrun(harness->core);
    harness_close(harness);
    return 0;
}

/* The core reports Closed while its workers are still writing; the harness, seeing the block
   change after Closed, must refuse to take it back. */
static int early_close(Harness *harness)
{
    for (unsigned attempt = 0; attempt < ATTEMPTS; attempt++) {
        bool caught = open_mid_write(harness, WORKERS, attempt);
        if (caught) {
            mork_core_debug_close_early(harness->core);
        }
        harness_close(harness); /* exits when a worker wrote after Closed */
        if (caught) {
            fprintf(stderr, "negative: the workers were mid-write and the early close went unnoticed\n");
            return 3;
        }
    }
    fprintf(stderr, "negative: never caught the workers mid-write in %d attempts\n", ATTEMPTS);
    return 3;
}

int main(int argc, char **argv)
{
    Harness harness;
    if (argc != 2 || !harness_start(&harness, WORKERS)) {
        fprintf(stderr, "usage: %s race|overrun|early-close\n", argv[0]);
        return 2;
    }
    int status = strcmp(argv[1], "race") == 0       ? race(&harness)
                 : strcmp(argv[1], "early-close") == 0 ? early_close(&harness)
                                                      : overrun(&harness);
    harness_stop(&harness);
    return status;
}
