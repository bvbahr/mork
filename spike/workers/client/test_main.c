/* Checks for the worker pattern: output lands in the client's slots intact, states and
   refusals behave, cancellation is safe in the middle of a write, and nothing allocates once
   the core is frozen. Exit status 0 only if every check holds; run it under the sanitizers.
   Usage: test [soak-rounds] */

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "harness.h"
#include "mork_core.h"
#include "payload.h"
#include "platform.h"

#define CHECK(condition) \
    do { \
        if (!(condition)) { \
            fprintf(stderr, "%s:%d: check failed: %s\n", __FILE__, __LINE__, #condition); \
            exit(1); \
        } \
    } while (0)

#define DEADLINE_NS UINT64_C(60000000000)
#define NOT_DELIVERED 0xFFu
/* Synthetic compute per block, tens of microseconds and then ten times that. */
#define SLOW_WORK_ROUNDS 20000u
#define HEAVY_WORK_ROUNDS 200000u

#define MAX_TEST_SLOTS 1024

typedef struct Expectations {
    uint64_t key[MAX_TEST_SLOTS];
    bool cancel_asked[MAX_TEST_SLOTS];
} Expectations;

static uint32_t slot_capacity(const Harness *harness, uint32_t slot)
{
    return slot < harness->spec.chunk_slots ? CHUNK_CAPACITY : MESH_CAPACITY;
}

static MorkKind slot_kind(const Harness *harness, uint32_t slot)
{
    return slot < harness->spec.chunk_slots ? MorkKind_Chunk : MorkKind_Mesh;
}

/* A delivered slot holds exactly what the core says it should, in the bytes the client sees. */
static void verify_output(const Harness *harness, uint32_t slot, uint64_t key, MorkSlotState delivered_state)
{
    MorkSlotView view = mork_core_slot(harness->core, slot);
    MorkExpected expected;
    mork_core_expected(slot_kind(harness, slot), key, &expected);
    CHECK(view.state == delivered_state);
    CHECK(view.key == key);
    if (expected.bytes > slot_capacity(harness, slot)) {
        CHECK(view.state == MorkSlotState_TooLarge);
        CHECK(view.needed == expected.bytes);
        CHECK(view.data == NULL);
    } else if (delivered_state == MorkSlotState_Ready) {
        CHECK(view.len == expected.bytes);
        CHECK(view.digest == expected.digest);
        CHECK(view.data != NULL || view.len == 0);
        CHECK(payload_digest(view.data, view.len) == expected.digest);
    }
}

/* Pumps until `wanted` completions have arrived, recording each slot's delivered state. */
static void collect(Harness *harness, unsigned wanted, uint8_t *delivered, unsigned slots)
{
    memset(delivered, NOT_DELIVERED, slots);
    uint64_t deadline = mork_core_now_ns() + DEADLINE_NS;
    unsigned arrived = 0;
    while (arrived < wanted) {
        CHECK(mork_core_now_ns() < deadline);
        const MorkView *view = harness_pump(harness);
        for (uint32_t i = 0; i < view->event_count; i++) {
            MorkSlotEvent event = view->events[i];
            CHECK(event.slot < slots);
            CHECK(delivered[event.slot] == NOT_DELIVERED);
            delivered[event.slot] = (uint8_t)event.state;
            arrived++;
        }
    }
}

static void request_all(Harness *harness, Expectations *expect, unsigned slots, uint64_t key_base)
{
    for (uint32_t slot = 0; slot < slots; slot++) {
        expect->key[slot] = key_base + slot;
        expect->cancel_asked[slot] = false;
        CHECK(mork_core_request(harness->core, slot, expect->key[slot]) == MorkResult_Ok);
    }
}

static void release_all(Harness *harness, unsigned slots)
{
    for (uint32_t slot = 0; slot < slots; slot++) {
        CHECK(mork_core_release(harness->core, slot) == MorkResult_Ok);
        CHECK(mork_core_slot(harness->core, slot).state == MorkSlotState_Free);
    }
}

/* Slots of both kinds fill with the right bytes, over and over, in sizes that vary. */
static void check_roundtrip(Harness *harness)
{
    enum { CHUNKS = 48, MESHES = 16, ROUNDS = 12, SLOTS = CHUNKS + MESHES };
    MorkSessionSpec spec = { .chunk_slots = CHUNKS, .mesh_slots = MESHES, .work_rounds = 0 };
    CHECK(harness_open(harness, spec));
    Expectations expect;
    uint8_t delivered[SLOTS];
    unsigned too_large = 0, empty = 0;
    uint32_t smallest = UINT32_MAX, largest = 0;
    for (unsigned round = 0; round < ROUNDS; round++) {
        request_all(harness, &expect, SLOTS, (uint64_t)round * 1000);
        collect(harness, SLOTS, delivered, SLOTS);
        for (uint32_t slot = 0; slot < SLOTS; slot++) {
            CHECK(delivered[slot] == MorkSlotState_Ready || delivered[slot] == MorkSlotState_TooLarge);
            verify_output(harness, slot, expect.key[slot], (MorkSlotState)delivered[slot]);
            MorkSlotView view = mork_core_slot(harness->core, slot);
            too_large += delivered[slot] == MorkSlotState_TooLarge;
            empty += delivered[slot] == MorkSlotState_Ready && view.len == 0;
            if (delivered[slot] == MorkSlotState_Ready && view.len > 0) {
                smallest = view.len < smallest ? view.len : smallest;
                largest = view.len > largest ? view.len : largest;
            }
        }
        release_all(harness, SLOTS);
    }
    CHECK(too_large > 0 && empty > 0 && smallest < 1024 && largest > 16 * 1024);
    printf("check roundtrip ok: %u slots x %u rounds, sizes %u..%u bytes, %u empty, %u too large\n", SLOTS, ROUNDS,
        smallest, largest, empty, too_large);
    harness_close(harness);
}

/* The API refuses misuse with a result code instead of corrupting a slot. */
static void check_refusals(Harness *harness)
{
    MorkSessionSpec nothing = { 0 };
    CHECK(mork_core_session_footprint(harness->core, &nothing).bytes == 0);
    CHECK(mork_core_request(harness->core, 0, 1) == MorkResult_BadState);

    MorkSessionSpec spec = { .chunk_slots = 4, .mesh_slots = 2, .work_rounds = 0 };
    MorkFootprint footprint = mork_core_session_footprint(harness->core, &spec);
    void *block = block_alloc(footprint.bytes, footprint.alignment);
    CHECK(block != NULL);
    CHECK(mork_core_session_begin(harness->core, block, footprint.bytes - 1, &spec) == MorkResult_BadBlock);
    CHECK(mork_core_session_begin(harness->core, (char *)block + 8, footprint.bytes, &spec) == MorkResult_BadBlock);
    CHECK(mork_core_session_begin(harness->core, block, footprint.bytes, NULL) == MorkResult_BadArgument);
    CHECK(mork_core_session_begin(harness->core, block, footprint.bytes, &spec) == MorkResult_Ok);
    CHECK(mork_core_session_begin(harness->core, block, footprint.bytes, &spec) == MorkResult_BadState);
    CHECK(mork_core_request(harness->core, 0, 1) == MorkResult_BadState); /* not frozen yet */
    /* Leaving before the freeze closes the session just the same. */
    CHECK(mork_core_disconnect(harness->core) == MorkResult_Ok);
    CHECK(mork_core_disconnect(harness->core) == MorkResult_BadState);
    while (harness_pump(harness)->state != MorkSessionState_Closed) {
    }
    block_free(block, footprint.bytes);

    CHECK(harness_open(harness, spec));
    uint8_t delivered[6];
    CHECK(mork_core_request(harness->core, 6, 1) == MorkResult_BadArgument);
    CHECK(mork_core_release(harness->core, 0) == MorkResult_BadState);
    CHECK(mork_core_cancel(harness->core, 0) == MorkResult_BadState);
    CHECK(mork_core_request(harness->core, 0, 1) == MorkResult_Ok);
    CHECK(mork_core_request(harness->core, 0, 2) == MorkResult_BadState);
    CHECK(mork_core_release(harness->core, 0) == MorkResult_BadState); /* not delivered yet */
    collect(harness, 1, delivered, 6);
    CHECK(mork_core_cancel(harness->core, 0) == MorkResult_BadState); /* done: nothing to cancel */
    CHECK(mork_core_release(harness->core, 0) == MorkResult_Ok);
    CHECK(mork_core_release(harness->core, 0) == MorkResult_BadState);
    CHECK(mork_core_slot(harness->core, 99).state == MorkSlotState_Free);
    printf("check refusals ok\n");
    harness_close(harness);
}

/* A slot cancelled in flight completes as Cancelled, or as Ready with intact bytes when the
   worker finished first; it never delivers a half-written payload as Ready. */
static void check_slot_cancel(Harness *harness)
{
    enum { SLOTS = 64 };
    MorkSessionSpec spec = { .chunk_slots = SLOTS / 2, .mesh_slots = SLOTS / 2, .work_rounds = SLOW_WORK_ROUNDS };
    CHECK(harness_open(harness, spec));
    Expectations expect;
    uint8_t delivered[SLOTS];
    request_all(harness, &expect, SLOTS, 7000);
    /* Every other slot from the back: those are still queued behind the slow work, so some
       cancels are certain to land before a worker looks at the slot. */
    for (uint32_t asked = 0; asked < SLOTS / 2; asked++) {
        uint32_t slot = SLOTS - 1 - 2 * asked;
        if (mork_core_cancel(harness->core, slot) == MorkResult_Ok) {
            expect.cancel_asked[slot] = true;
        }
    }
    collect(harness, SLOTS, delivered, SLOTS);
    unsigned cancelled = 0;
    for (uint32_t slot = 0; slot < SLOTS; slot++) {
        MorkSlotState state = (MorkSlotState)delivered[slot];
        if (state == MorkSlotState_Cancelled) {
            CHECK(expect.cancel_asked[slot]);
            CHECK(mork_core_slot(harness->core, slot).data == NULL);
            cancelled++;
        } else {
            verify_output(harness, slot, expect.key[slot], state);
        }
    }
    CHECK(cancelled > 0);
    release_all(harness, SLOTS);
    printf("check slot-cancel ok: %u of %u asked slots cancelled\n", cancelled, SLOTS / 2);
    harness_close(harness);
}

/* A cancel that arrives while the worker is in the middle of the payload stops the write and
   completes the slot as Cancelled with no data. A missed window (the write ended first, as a
   loaded host can make happen) is retried; the check needs every landed cancel to count as
   mid-write, and enough of them to land. */
static void check_slot_cancel_mid_write(Harness *harness)
{
    enum { LANDED_WANTED = 3, MAX_ATTEMPTS = 40 };
    MorkSessionSpec spec = { .chunk_slots = 1, .mesh_slots = 0, .work_rounds = HEAVY_WORK_ROUNDS };
    unsigned landed = 0, attempts = 0;
    while (landed < LANDED_WANTED && attempts < MAX_ATTEMPTS) {
        CHECK(harness_open(harness, spec));
        CHECK(mork_core_request(harness->core, 0, harness_long_key(MorkKind_Chunk, CHUNK_CAPACITY, attempts)) == MorkResult_Ok);
        if (harness_await_writing(harness, 0)) {
            sleep_us(200 + 100 * landed); /* past the first blocks, well before the last */
            uint64_t before = harness_pump(harness)->stats.cancelled_mid_write;
            if (mork_core_cancel(harness->core, 0) == MorkResult_Ok) {
                uint8_t delivered[1];
                collect(harness, 1, delivered, 1);
                bool stopped_mid_write = mork_core_view(harness->core)->stats.cancelled_mid_write == before + 1;
                if (delivered[0] == MorkSlotState_Cancelled && stopped_mid_write) {
                    CHECK(mork_core_slot(harness->core, 0).data == NULL);
                    landed++;
                }
            }
        }
        attempts++;
        harness_close(harness);
    }
    CHECK(landed == LANDED_WANTED);
    printf("check slot-cancel-mid-write ok: %u cancels stopped a write, in %u attempts\n", landed, attempts);
}

/* Disconnecting while workers are in the middle of writing: they stop within a block, the core
   reports Closed only when none is left, and the block can then be freed (the harness checks
   its guards, the sanitizers the rest). Repeated, so the cancel lands at different points. */
static void check_disconnect_mid_write(Harness *harness)
{
    enum { SLOTS = 48, ATTEMPTS = 6 };
    MorkSessionSpec spec = { .chunk_slots = SLOTS / 2, .mesh_slots = SLOTS / 2, .work_rounds = HEAVY_WORK_ROUNDS };
    uint64_t slowest = 0, mid_write_before = mork_core_view(harness->core)->stats.cancelled_mid_write;
    for (unsigned attempt = 0; attempt < ATTEMPTS; attempt++) {
        CHECK(harness_open(harness, spec));
        Expectations expect;
        request_all(harness, &expect, SLOTS, 100u * attempt);
        CHECK(harness_await_writing(harness, HARNESS_ANY_SLOT));
        sleep_us(200 + 300 * attempt); /* let the write get past its first blocks */
        uint64_t elapsed = harness_close(harness);
        slowest = elapsed > slowest ? elapsed : slowest;
        CHECK(mork_core_request(harness->core, 0, 1) == MorkResult_BadState);
        CHECK(mork_core_slot(harness->core, 0).data == NULL);
    }
    const MorkView *view = mork_core_view(harness->core);
    CHECK(view->stats.cancelled_mid_write > mid_write_before);
    printf("check disconnect-mid-write ok: %" PRIu64 " writes stopped mid-way, slowest close %" PRIu64 " us\n",
        view->stats.cancelled_mid_write - mid_write_before, slowest / 1000);
}

static uint32_t next_random(uint32_t *state)
{
    *state = *state * 1664525u + 1013904223u;
    return *state >> 8;
}

/* Randomised use: requests, cancels, releases and an abrupt disconnect, every delivery verified. */
static void check_soak(Harness *harness, unsigned rounds)
{
    enum { CHUNKS = 24, MESHES = 12, SLOTS = CHUNKS + MESHES };
    enum { IDLE, IN_FLIGHT };
    uint32_t random = 12345;
    for (unsigned session = 0; session < 4; session++) {
        MorkSessionSpec spec = { .chunk_slots = CHUNKS, .mesh_slots = MESHES, .work_rounds = 30 * session };
        CHECK(harness_open(harness, spec));
        Expectations expect = { { 0 }, { false } };
        uint8_t phase[SLOTS] = { IDLE };
        for (unsigned round = 0; round < rounds; round++) {
            for (uint32_t slot = 0; slot < SLOTS; slot++) {
                uint32_t roll = next_random(&random) % 100;
                if (phase[slot] == IDLE && roll < 40) {
                    expect.key[slot] = next_random(&random);
                    expect.cancel_asked[slot] = false;
                    MorkResult result = mork_core_request(harness->core, slot, expect.key[slot]);
                    CHECK(result == MorkResult_Ok);
                    phase[slot] = IN_FLIGHT;
                } else if (phase[slot] == IN_FLIGHT && roll < 8 && mork_core_cancel(harness->core, slot) == MorkResult_Ok) {
                    expect.cancel_asked[slot] = true;
                }
            }
            const MorkView *view = harness_pump(harness);
            for (uint32_t i = 0; i < view->event_count; i++) {
                MorkSlotEvent event = view->events[i];
                CHECK(phase[event.slot] == IN_FLIGHT);
                if (event.state == MorkSlotState_Cancelled) {
                    CHECK(expect.cancel_asked[event.slot]);
                } else {
                    verify_output(harness, event.slot, expect.key[event.slot], event.state);
                }
                CHECK(mork_core_release(harness->core, event.slot) == MorkResult_Ok);
                phase[event.slot] = IDLE;
            }
            sleep_us(50);
        }
        harness_close(harness); /* with whatever is still in flight */
    }
    printf("check soak ok: 4 sessions x %u rounds\n", rounds);
}

/* More completions are waiting than one pump delivers: each pump hands over at most
   EVENTS_PER_PUMP, the rest carry over to the next, and nothing is lost or delivered twice. */
static void check_event_cap(Harness *harness)
{
    enum { CHUNKS = 600, MESHES = 100, SLOTS = CHUNKS + MESHES };
    MorkSessionSpec spec = { .chunk_slots = CHUNKS, .mesh_slots = MESHES, .work_rounds = 0 };
    CHECK(harness_open(harness, spec));
    Expectations expect;
    request_all(harness, &expect, SLOTS, 50000);
    /* Let every worker finish first, so the first pump finds far more than it may deliver. */
    uint64_t deadline = mork_core_now_ns() + DEADLINE_NS;
    for (uint32_t slot = 0; slot < SLOTS; slot++) {
        MorkSlotState state;
        while ((state = mork_core_slot(harness->core, slot).state) == MorkSlotState_Queued
            || state == MorkSlotState_Writing) {
            CHECK(mork_core_now_ns() < deadline);
        }
    }
    uint8_t delivered[SLOTS];
    memset(delivered, NOT_DELIVERED, sizeof delivered);
    unsigned arrived = 0, capped_pumps = 0;
    while (arrived < SLOTS) {
        CHECK(mork_core_now_ns() < deadline);
        const MorkView *view = harness_pump(harness);
        CHECK(view->event_count <= EVENTS_PER_PUMP);
        capped_pumps += view->event_count == EVENTS_PER_PUMP;
        for (uint32_t i = 0; i < view->event_count; i++) {
            CHECK(delivered[view->events[i].slot] == NOT_DELIVERED);
            delivered[view->events[i].slot] = (uint8_t)view->events[i].state;
            arrived++;
        }
    }
    CHECK(capped_pumps >= 2);
    for (uint32_t slot = 0; slot < SLOTS; slot++) {
        verify_output(harness, slot, expect.key[slot], (MorkSlotState)delivered[slot]);
    }
    printf("check event-cap ok: %u completions over %u full pumps of %u\n", SLOTS, capped_pumps, (unsigned)EVENTS_PER_PUMP);
    harness_close(harness);
}

/* Shutting down with a session active and jobs in flight stops every worker, takes the session
   block back, and leaves a core that refuses everything instead of accepting work nobody will do. */
static void check_shutdown_in_flight(void)
{
    enum { SLOTS = 48 };
    Harness harness;
    CHECK(harness_start(&harness, 3));
    MorkSessionSpec spec = { .chunk_slots = SLOTS / 2, .mesh_slots = SLOTS / 2, .work_rounds = HEAVY_WORK_ROUNDS };
    CHECK(harness_open(&harness, spec));
    Expectations expect;
    request_all(&harness, &expect, SLOTS, 900);
    CHECK(harness_await_writing(&harness, HARNESS_ANY_SLOT));
    harness_shutdown(&harness);

    CHECK(mork_core_view(harness.core)->state == MorkSessionState_ShutDown);
    CHECK(mork_core_request(harness.core, 0, 1) == MorkResult_BadState);
    CHECK(mork_core_cancel(harness.core, 0) == MorkResult_BadState);
    CHECK(mork_core_release(harness.core, 0) == MorkResult_BadState);
    CHECK(mork_core_freeze(harness.core) == MorkResult_BadState);
    CHECK(mork_core_disconnect(harness.core) == MorkResult_BadState);
    MorkFootprint footprint = mork_core_session_footprint(harness.core, &spec);
    void *block = block_alloc(footprint.bytes, footprint.alignment);
    CHECK(block != NULL);
    CHECK(mork_core_session_begin(harness.core, block, footprint.bytes, &spec) == MorkResult_BadState);
    block_free(block, footprint.bytes);
    CHECK(harness_pump(&harness)->state == MorkSessionState_ShutDown);
    CHECK(mork_core_slot(harness.core, 0).state == MorkSlotState_Free);
    harness_stop(&harness);
    printf("check shutdown-in-flight ok: workers joined, every call refused afterwards\n");
}

static void print_allocations(void)
{
    MorkAllocReport report;
    mork_core_alloc_report(&report);
    printf("allocations process=%" PRIu64 " (%" PRIu64 " B) session=%" PRIu64 " frozen=%" PRIu64 "\n",
        report.phases[MorkPhase_Process].allocs, report.phases[MorkPhase_Process].bytes,
        report.phases[MorkPhase_Session].allocs, report.phases[MorkPhase_Frozen].allocs);
}

/* Nothing on any core thread allocated while frozen, and the counter would have noticed. */
static void check_no_allocation_when_frozen(Harness *harness)
{
    MorkAllocReport report;
    mork_core_alloc_report(&report);
    CHECK(report.phases[MorkPhase_Frozen].allocs == 0);
    CHECK(report.phases[MorkPhase_Process].allocs > 0); /* the workers' own start */

    MorkSessionSpec spec = { .chunk_slots = 2, .mesh_slots = 1, .work_rounds = 0 };
    CHECK(harness_open(harness, spec));
    mork_core_debug_allocate();
    mork_core_alloc_report(&report);
    CHECK(report.phases[MorkPhase_Frozen].allocs == 1);
    harness_close(harness);
    printf("check allocations ok: none while frozen, and a deliberate one was counted\n");
}

int main(int argc, char **argv)
{
    unsigned soak_rounds = argc > 1 ? (unsigned)atoi(argv[1]) : 400;
    static const unsigned worker_counts[] = { 1, 3, 8 };
    for (size_t i = 0; i < sizeof worker_counts / sizeof worker_counts[0]; i++) {
        Harness harness;
        CHECK(harness_start(&harness, worker_counts[i]));
        printf("-- %u workers\n", worker_counts[i]);
        check_roundtrip(&harness);
        check_refusals(&harness);
        check_slot_cancel(&harness);
        check_slot_cancel_mid_write(&harness);
        check_disconnect_mid_write(&harness);
        check_event_cap(&harness);
        check_soak(&harness, soak_rounds);
        harness_stop(&harness);
    }
    check_shutdown_in_flight();
    Harness harness;
    CHECK(harness_start(&harness, 2));
    print_allocations();
    check_no_allocation_when_frozen(&harness);
    harness_stop(&harness);
    printf("all checks passed\n");
    return 0;
}
