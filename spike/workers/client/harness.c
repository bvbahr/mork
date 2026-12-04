#include "harness.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "platform.h"

/* Under ASan the guards are poisoned too, so a stray write by the core is reported with its
   own stack instead of being found afterwards. */
#if defined(__SANITIZE_ADDRESS__)
#include <sanitizer/asan_interface.h>
#else
#define ASAN_POISON_MEMORY_REGION(address, bytes) ((void)(address), (void)(bytes))
#define ASAN_UNPOISON_MEMORY_REGION(address, bytes) ((void)(address), (void)(bytes))
#endif

#define MAX_CLOSE_PUMPS 5000000
#define AWAIT_WRITING_NS UINT64_C(2000000000)
#define QUIET_US 5000

static unsigned char *guard_before(const Harness *harness)
{
    return harness->session_allocation;
}

static unsigned char *guard_after(const Harness *harness)
{
    return (unsigned char *)harness->session + harness->session_bytes;
}

bool harness_start(Harness *harness, unsigned workers)
{
    memset(harness, 0, sizeof *harness);
    MorkConfig config = { .api_version = MORK_API_VERSION, .worker_threads = workers };
    MorkFootprint footprint = mork_core_footprint(&config);
    if (footprint.bytes == 0) {
        return false;
    }
    harness->process_bytes = footprint.bytes;
    harness->process_block = block_alloc(footprint.bytes, footprint.alignment);
    if (harness->process_block == NULL) {
        return false;
    }
    harness->core = mork_core_init(harness->process_block, footprint.bytes, &config);
    return harness->core != NULL;
}


bool harness_open(Harness *harness, MorkSessionSpec spec)
{
    MorkFootprint footprint = mork_core_session_footprint(harness->core, &spec);
    if (footprint.bytes == 0) {
        return false;
    }
    /* The lent part starts one guard in, which keeps its alignment as long as the guard is a
       multiple of it. */
    harness->session_allocation_bytes = footprint.bytes + 2 * GUARD_BYTES;
    harness->session_allocation = block_alloc(harness->session_allocation_bytes, footprint.alignment);
    if (harness->session_allocation == NULL) {
        return false;
    }
    harness->session = (char *)harness->session_allocation + GUARD_BYTES;
    harness->session_bytes = footprint.bytes;
    harness->spec = spec;
    memset(guard_before(harness), GUARD_PATTERN, GUARD_BYTES);
    memset(guard_after(harness), GUARD_PATTERN, GUARD_BYTES);
    ASAN_POISON_MEMORY_REGION(guard_before(harness), GUARD_BYTES);
    ASAN_POISON_MEMORY_REGION(guard_after(harness), GUARD_BYTES);
    return mork_core_session_begin(harness->core, harness->session, footprint.bytes, &spec) == MorkResult_Ok
        && mork_core_freeze(harness->core) == MorkResult_Ok;
}

const MorkView *harness_pump(Harness *harness)
{
    mork_core_pump(harness->core);
    return mork_core_view(harness->core);
}

static bool any_slot_writing(const Harness *harness)
{
    for (uint32_t slot = 0; slot < harness->spec.chunk_slots + harness->spec.mesh_slots; slot++) {
        if (mork_core_slot(harness->core, slot).state == MorkSlotState_Writing) {
            return true;
        }
    }
    return false;
}

bool harness_await_writing(const Harness *harness, uint32_t slot)
{
    uint64_t deadline = mork_core_now_ns() + AWAIT_WRITING_NS;
    while (mork_core_now_ns() < deadline) {
        if (slot == HARNESS_ANY_SLOT) {
            if (any_slot_writing(harness)) {
                return true;
            }
            continue;
        }
        MorkSlotState state = mork_core_slot(harness->core, slot).state;
        if (state == MorkSlotState_Writing) {
            return true;
        }
        if (state != MorkSlotState_Queued) {
            return false;
        }
    }
    return false;
}

uint64_t harness_long_key(MorkKind kind, uint32_t bytes, uint64_t first)
{
    for (uint64_t key = first;; key++) {
        MorkExpected expected;
        mork_core_expected(kind, key, &expected);
        if (expected.bytes >= bytes) {
            return key;
        }
    }
}

/* Unpoisons the guards, since the block is about to be freed, and checks them. */
static bool guards_intact(const Harness *harness)
{
    const unsigned char *before = guard_before(harness);
    const unsigned char *after = guard_after(harness);
    ASAN_UNPOISON_MEMORY_REGION(before, GUARD_BYTES);
    ASAN_UNPOISON_MEMORY_REGION(after, GUARD_BYTES);
    for (size_t i = 0; i < GUARD_BYTES; i++) {
        if (before[i] != GUARD_PATTERN || after[i] != GUARD_PATTERN) {
            return false;
        }
    }
    return true;
}

/* Gives up the session block once the core has let go of it. Both are checked: the guards,
   for a write outside the block, and the block itself over a quiet moment, because a worker
   still writing, as after a Closed reported too early, would change it. */
static void release_session(Harness *harness)
{
    void *snapshot = malloc(harness->session_bytes);
    if (snapshot == NULL) {
        fprintf(stderr, "harness: out of memory\n");
        exit(1);
    }
    memcpy(snapshot, harness->session, harness->session_bytes);
    sleep_us(QUIET_US);
    if (memcmp(snapshot, harness->session, harness->session_bytes) != 0) {
        fprintf(stderr, "harness: the core wrote the session block after reporting it closed\n");
        exit(1);
    }
    free(snapshot);
    if (!guards_intact(harness)) {
        fprintf(stderr, "harness: the core wrote outside the session block\n");
        exit(1);
    }
    block_free(harness->session_allocation, harness->session_allocation_bytes);
    harness->session_allocation = NULL;
    harness->session = NULL;
}

uint64_t harness_close(Harness *harness)
{
    uint64_t started = mork_core_now_ns();
    if (mork_core_disconnect(harness->core) != MorkResult_Ok) {
        fprintf(stderr, "harness: disconnect refused\n");
        exit(1);
    }
    int pumps = 0;
    while (harness_pump(harness)->state != MorkSessionState_Closed) {
        if (++pumps > MAX_CLOSE_PUMPS) {
            fprintf(stderr, "harness: the session never closed\n");
            exit(1);
        }
    }
    uint64_t elapsed = mork_core_now_ns() - started;
    release_session(harness);
    return elapsed;
}

void harness_shutdown(Harness *harness)
{
    mork_core_shutdown(harness->core);
    if (harness->session != NULL) {
        release_session(harness);
    }
}

void harness_stop(Harness *harness)
{
    if (harness->core != NULL) {
        harness_shutdown(harness);
    }
    block_free(harness->process_block, harness->process_bytes);
    memset(harness, 0, sizeof *harness);
}
