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

static int race(Harness *harness)
{
    MorkSessionSpec spec = { .chunk_slots = 1, .mesh_slots = 0, .work_rounds = 100000 };
    if (!harness_open(harness, spec)) {
        return 1;
    }
    /* Key 3 is a dense chunk: many blocks, so the write outlasts the read below. */
    uint64_t key = 3;
    for (; key < 1000; key++) {
        MorkExpected expected;
        mork_core_expected(MorkKind_Chunk, key, &expected);
        if (expected.bytes == CHUNK_CAPACITY) {
            break;
        }
    }
    mork_core_request(harness->core, 0, key);
    while (mork_core_slot(harness->core, 0).state != MorkSlotState_Writing) {
    }
    sleep_us(500);
    const volatile uint8_t *payload = mork_core_debug_payload(harness->core, 0);
    uint8_t seen = payload[0];
    printf("read %u while the worker was writing\n", seen);
    harness_close(harness);
    return 0;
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
