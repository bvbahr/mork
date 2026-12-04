/* Deliberate faults, to prove the sanitizer runs would see the real thing. Each must make its
   sanitizer report and exit nonzero; scripts/test.sh checks that they do.
   Usage: negative race|overrun
     race     reads a payload a worker is still writing (ThreadSanitizer: data race)
     overrun  the core writes one byte past the session block (AddressSanitizer: heap-buffer-overflow) */

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "harness.h"
#include "mork_core.h"
#include "platform.h"

#define HEAVY_WORK_ROUNDS 200000u
#define ATTEMPTS 10

/* Opens a one-slot session whose dense chunk takes many slow blocks, requests it, and returns
   once the worker is writing; false when the window was missed. */
static bool open_mid_write(Harness *harness, unsigned attempt)
{
    MorkSessionSpec spec = { .chunk_slots = 1, .mesh_slots = 0, .work_rounds = HEAVY_WORK_ROUNDS };
    if (!harness_open(harness, spec)) {
        fprintf(stderr, "negative: the session was refused\n");
        exit(2);
    }
    if (mork_core_request(harness->core, 0, harness_long_key(MorkKind_Chunk, CHUNK_CAPACITY, attempt)) != MorkResult_Ok) {
        fprintf(stderr, "negative: the request was refused\n");
        exit(2);
    }
    return harness_await_writing(harness, 0);
}

static int race(Harness *harness)
{
    for (unsigned attempt = 0; attempt < ATTEMPTS; attempt++) {
        if (!open_mid_write(harness, attempt)) {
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

int main(int argc, char **argv)
{
    Harness harness;
    if (argc != 2 || !harness_start(&harness, 2)) {
        fprintf(stderr, "usage: %s race|overrun\n", argv[0]);
        return 2;
    }
    int status = strcmp(argv[1], "race") == 0 ? race(&harness) : overrun(&harness);
    harness_stop(&harness);
    return status;
}
