/* Measures what the worker pattern costs. Every number prints as key=value on one line per
   measurement, so a script can collect them.
   Usage: bench run   [workers= chunks= meshes= work= secs= inflight= pump_us= touch= constant=]
          bench cancel [workers= slots= work= trials=]
          bench memory [workers= chunks= meshes=]
   `work` is the synthetic compute per 512-byte block (spin rounds); `inflight` bounds the
   requests outstanding (0 means every slot); `pump_us` is the pause between pumps (0 spins);
   `touch=0` leaves the payload unread by the client; `constant=1` has the workers write a fixed
   block instead of generating words, the baseline for the pattern's own cost. */

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "harness.h"
#include "mork_core.h"
#include "platform.h"

#define MAX_SAMPLES (1u << 22)

typedef struct Params {
    unsigned workers, chunks, meshes, work, secs, inflight, pump_us, touch, slots, trials, thp, constant;
} Params;

typedef struct Samples {
    uint64_t *values;
    size_t count;
} Samples;

static void samples_init(Samples *samples)
{
    samples->values = malloc(MAX_SAMPLES * sizeof *samples->values);
    samples->count = 0;
}

static void samples_add(Samples *samples, uint64_t value)
{
    if (samples->count < MAX_SAMPLES) {
        samples->values[samples->count++] = value;
    }
}

static int compare_u64(const void *a, const void *b)
{
    uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return (x > y) - (x < y);
}

static uint64_t percentile(Samples *samples, double fraction)
{
    if (samples->count == 0) {
        return 0;
    }
    return samples->values[(size_t)((double)(samples->count - 1) * fraction)];
}

/* Prints `<name>_p50 _p90 _p99 _max` in microseconds, sorting the samples. */
static void print_micros(const char *name, Samples *samples)
{
    qsort(samples->values, samples->count, sizeof *samples->values, compare_u64);
    printf("%s_p50_us=%.1f %s_p90_us=%.1f %s_p99_us=%.1f %s_max_us=%.1f\n", name,
        (double)percentile(samples, 0.50) / 1e3, name, (double)percentile(samples, 0.90) / 1e3, name,
        (double)percentile(samples, 0.99) / 1e3, name, (double)percentile(samples, 1.0) / 1e3);
}

static Params parse(int argc, char **argv)
{
    Params params = { .workers = 4, .chunks = 128, .meshes = 128, .work = 0, .secs = 3, .inflight = 0, .pump_us = 0,
        .touch = 1, .slots = 128, .trials = 40 };
    struct {
        const char *name;
        unsigned *target;
    } fields[] = { { "workers", &params.workers }, { "chunks", &params.chunks }, { "meshes", &params.meshes },
        { "work", &params.work }, { "secs", &params.secs }, { "inflight", &params.inflight },
        { "pump_us", &params.pump_us }, { "touch", &params.touch }, { "slots", &params.slots },
        { "trials", &params.trials }, { "thp", &params.thp },
        { "constant", &params.constant } };
    for (int i = 2; i < argc; i++) {
        bool known = false;
        for (size_t f = 0; f < sizeof fields / sizeof fields[0]; f++) {
            size_t length = strlen(fields[f].name);
            if (strncmp(argv[i], fields[f].name, length) == 0 && argv[i][length] == '=') {
                *fields[f].target = (unsigned)strtoul(argv[i] + length + 1, NULL, 10);
                known = true;
            }
        }
        if (!known) {
            fprintf(stderr, "bench: unknown argument %s\n", argv[i]);
            exit(2);
        }
    }
    return params;
}

static void must_start(Harness *harness, unsigned workers)
{
    if (!harness_start(harness, workers)) {
        fprintf(stderr, "bench: the core refused to start with %u workers\n", workers);
        exit(1);
    }
}

static void must_open(Harness *harness, unsigned chunks, unsigned meshes, unsigned work, unsigned constant)
{
    MorkSessionSpec spec = { .chunk_slots = chunks, .mesh_slots = meshes, .work_rounds = work, .constant_fill = constant };
    if (!harness_open(harness, spec)) {
        fprintf(stderr, "bench: the session was refused\n");
        exit(1);
    }
}

/* What a consumer does with a ready payload at the least: read every byte once. */
static uint64_t touch_bytes(const uint8_t *data, uint32_t len)
{
    uint64_t sum = 0;
    for (uint32_t offset = 0; offset + 8 <= len; offset += 8) {
        uint64_t word;
        memcpy(&word, data + offset, sizeof word);
        sum += word;
    }
    return sum;
}

/* Keeps slots in flight for a while and measures the whole pipeline from the client's side. */
static void run(const Params *params)
{
    Harness harness;
    must_start(&harness, params->workers);
    unsigned slots = params->chunks + params->meshes;
    must_open(&harness, params->chunks, params->meshes, params->work, params->constant);
    unsigned limit = params->inflight == 0 || params->inflight > slots ? slots : params->inflight;

    uint64_t *requested_at = calloc(slots, sizeof *requested_at);
    /* A first-in first-out ring of free slots, so that every slot, of both kinds, gets used. */
    uint32_t *free_slots = malloc(slots * sizeof *free_slots);
    unsigned free_head = 0, free_count = slots;
    for (unsigned i = 0; i < slots; i++) {
        free_slots[i] = i;
    }
    Samples latency, queued, service, pump;
    samples_init(&latency);
    samples_init(&queued);
    samples_init(&service);
    samples_init(&pump);

    uint64_t ready[2] = { 0 }, too_large = 0, bytes = 0, written[2] = { 0 }, consumed = 0, key = 1;
    unsigned inflight = 0;
    MorkStats before = harness_pump(&harness)->stats;
    uint64_t user_before, kernel_before;
    cpu_times(&user_before, &kernel_before);
    uint64_t start = mork_core_now_ns();
    uint64_t end = start + (uint64_t)params->secs * UINT64_C(1000000000);
    uint64_t now = start;
    while (now < end) {
        while (inflight < limit && free_count > 0) {
            uint32_t slot = free_slots[free_head];
            free_head = (free_head + 1) % slots;
            free_count--;
            requested_at[slot] = mork_core_now_ns();
            if (mork_core_request(harness.core, slot, key++) != MorkResult_Ok) {
                fprintf(stderr, "bench: request refused\n");
                exit(1);
            }
            inflight++;
        }
        uint64_t before_pump = mork_core_now_ns();
        const MorkView *view = harness_pump(&harness);
        now = mork_core_now_ns();
        samples_add(&pump, now - before_pump);
        for (uint32_t i = 0; i < view->event_count; i++) {
            uint32_t slot = view->events[i].slot;
            MorkSlotView slot_view = mork_core_slot(harness.core, slot);
            unsigned kind = slot < params->chunks ? 0 : 1;
            samples_add(&latency, now - requested_at[slot]);
            samples_add(&queued, slot_view.queued_ns);
            samples_add(&service, slot_view.service_ns);
            if (slot_view.state == MorkSlotState_Ready) {
                ready[kind]++;
                bytes += slot_view.len;
                written[kind] += slot_view.len;
                consumed += params->touch ? touch_bytes(slot_view.data, slot_view.len) : 0;
            } else {
                too_large++;
            }
            if (mork_core_release(harness.core, slot) != MorkResult_Ok) {
                fprintf(stderr, "bench: release refused\n");
                exit(1);
            }
            free_slots[(free_head + free_count++) % slots] = slot;
            inflight--;
        }
        if (params->pump_us > 0) {
            sleep_us(params->pump_us);
        }
    }
    uint64_t elapsed = now - start;
    uint64_t user_after, kernel_after;
    cpu_times(&user_after, &kernel_after);
    MorkStats after = mork_core_view(harness.core)->stats;
    uint64_t closing = harness_close(&harness);
    uint64_t total = ready[0] + ready[1] + too_large;
    double seconds = (double)elapsed / 1e9;

    printf("run workers=%u chunks=%u meshes=%u work=%u inflight=%u pump_us=%u touch=%u constant=%u secs=%.2f\n",
        params->workers, params->chunks, params->meshes, params->work, limit, params->pump_us, params->touch,
        params->constant, seconds);
    printf("completed=%" PRIu64 " rate_per_s=%.0f mb_per_s=%.1f too_large=%" PRIu64 " consumed=%" PRIu64 "\n", total,
        (double)total / seconds, (double)bytes / seconds / 1e6, too_large, consumed & 1);
    printf("fill_chunk=%.3f fill_mesh=%.3f\n",
        ready[0] ? (double)written[0] / ((double)ready[0] * CHUNK_CAPACITY) : 0.0,
        ready[1] ? (double)written[1] / ((double)ready[1] * MESH_CAPACITY) : 0.0);
    print_micros("latency", &latency);
    print_micros("queued", &queued);
    print_micros("service", &service);
    print_micros("pump", &pump);
    uint64_t acquired = after.lock_acquired - before.lock_acquired;
    uint64_t contended = after.lock_contended - before.lock_contended;
    printf("lock_acquired=%" PRIu64 " lock_contended=%" PRIu64 " lock_contended_pct=%.2f lock_wait_us=%.1f "
           "worker_sleeps=%" PRIu64 " close_us=%.1f\n",
        acquired, contended, acquired ? 100.0 * (double)contended / (double)acquired : 0.0,
        (double)(after.lock_wait_ns - before.lock_wait_ns) / 1e3, after.worker_sleeps - before.worker_sleeps,
        (double)closing / 1e3);
    /* Busy time over the workers' wall time: low means the workers waited for the client, high
       means they, or the queue they share, were the limit. */
    double busy_ns = (double)(after.worker_busy_ns - before.worker_busy_ns);
    /* CPU of the whole process (client and workers) in cores, split into user and kernel mode:
       kernel time is the futex wake-ups and sleeps a request costs when a worker is parked. */
    printf("worker_busy_pct=%.1f cpu_user_cores=%.2f cpu_kernel_cores=%.2f\n",
        100.0 * busy_ns / ((double)elapsed * params->workers), (double)(user_after - user_before) / (double)elapsed,
        (double)(kernel_after - kernel_before) / (double)elapsed);
    harness_stop(&harness);
}

/* What one 512-byte block costs a worker at `work` rounds: the median over a dense chunk, which
   is the unit a cancellation latency is read in, since a worker looks for one between blocks. */
static double block_micros(Harness *harness, unsigned work)
{
    enum { REPEATS = 25, BLOCKS = CHUNK_CAPACITY / 512 };
    must_open(harness, 1, 0, work, 0);
    uint64_t key = harness_long_key(MorkKind_Chunk, CHUNK_CAPACITY, 1);
    Samples service;
    samples_init(&service);
    for (unsigned repeat = 0; repeat < REPEATS; repeat++) {
        if (mork_core_request(harness->core, 0, key) != MorkResult_Ok) {
            exit(1);
        }
        while (harness_pump(harness)->event_count == 0) {
        }
        samples_add(&service, mork_core_slot(harness->core, 0).service_ns);
        mork_core_release(harness->core, 0);
    }
    qsort(service.values, service.count, sizeof *service.values, compare_u64);
    double block = (double)percentile(&service, 0.5) / BLOCKS / 1e3;
    free(service.values);
    harness_close(harness);
    return block;
}

/* How long a cancel takes to take effect: a whole session while workers are mid-write, and one
   slot. Each block costs `work` rounds of synthetic compute, which bounds the latency from
   below; pick `work` so that blocks are long enough to catch a worker in the middle of one. */
static void cancel(const Params *params)
{
    Harness harness;
    must_start(&harness, params->workers);
    double block = block_micros(&harness, params->work);
    Samples session_close, slot_cancel;
    samples_init(&session_close);
    samples_init(&slot_cancel);
    for (unsigned trial = 0; trial < params->trials; trial++) {
        must_open(&harness, params->slots, 0, params->work, 0);
        for (uint32_t slot = 0; slot < params->slots; slot++) {
            if (mork_core_request(harness.core, slot, 1000u * trial + slot) != MorkResult_Ok) {
                exit(1);
            }
        }
        bool caught = harness_await_writing(&harness, HARNESS_ANY_SLOT);
        sleep_us(100 + 37 * (trial % 11)); /* let the writes get past their first blocks */
        uint64_t closing = harness_close(&harness);
        if (caught) {
            samples_add(&session_close, closing);
        }

        /* One slot: a long output, cancelled once a worker is writing it. */
        must_open(&harness, 1, 0, params->work, 0);
        if (mork_core_request(harness.core, 0, harness_long_key(MorkKind_Chunk, CHUNK_CAPACITY, trial)) != MorkResult_Ok) {
            exit(1);
        }
        caught = harness_await_writing(&harness, 0);
        sleep_us(150 + 41 * (trial % 7)); /* a few blocks in, not at the first check */
        uint64_t asked = mork_core_now_ns();
        if (caught && mork_core_cancel(harness.core, 0) == MorkResult_Ok) {
            const MorkView *view = harness_pump(&harness);
            while (view->event_count == 0) {
                view = harness_pump(&harness);
            }
            if (view->events[0].state == MorkSlotState_Cancelled) {
                samples_add(&slot_cancel, mork_core_now_ns() - asked);
            }
        }
        harness_close(&harness);
    }
    const MorkView *view = mork_core_view(harness.core);
    printf("cancel workers=%u slots=%u work=%u block_us=%.1f trials=%u cancelled=%" PRIu64 " mid_write=%" PRIu64 "\n",
        params->workers, params->slots, params->work, block, params->trials, view->stats.jobs_cancelled,
        view->stats.cancelled_mid_write);
    print_micros("session_close", &session_close);
    print_micros("slot_cancel", &slot_cancel);
    harness_stop(&harness);
}

/* The memory the slots take: the block the client allocates, what the core touches while
   setting it up, and what filling every slot once touches. */
static void memory(const Params *params)
{
    Harness harness;
    must_start(&harness, params->workers);
    size_t resident_start = resident_bytes();
    MorkSessionSpec spec = { .chunk_slots = params->chunks, .mesh_slots = params->meshes, .work_rounds = 0 };
    MorkFootprint footprint = mork_core_session_footprint(harness.core, &spec);
    must_open(&harness, params->chunks, params->meshes, 0, 0);
    size_t resident_open = resident_bytes();
    unsigned slots = params->chunks + params->meshes;
    uint64_t used = 0;
    for (uint32_t slot = 0; slot < slots; slot++) {
        if (mork_core_request(harness.core, slot, 5000u + slot) != MorkResult_Ok) {
            exit(1);
        }
    }
    unsigned arrived = 0;
    while (arrived < slots) {
        const MorkView *view = harness_pump(&harness);
        for (uint32_t i = 0; i < view->event_count; i++, arrived++) {
            used += mork_core_slot(harness.core, view->events[i].slot).len;
        }
    }
    size_t resident_full = resident_bytes();
    size_t payload_capacity = (size_t)params->chunks * CHUNK_CAPACITY + (size_t)params->meshes * MESH_CAPACITY;
    printf("memory workers=%u chunks=%u meshes=%u thp=%u\n", params->workers, params->chunks, params->meshes,
        params->thp);
    printf("block_bytes=%zu payload_capacity_bytes=%zu overhead_bytes=%zu overhead_per_slot=%.1f\n", footprint.bytes,
        payload_capacity, footprint.bytes - payload_capacity, (double)(footprint.bytes - payload_capacity) / slots);
    printf("process_block_bytes=%zu rss_open_kib=%zu rss_full_kib=%zu used_payload_bytes=%" PRIu64
           " used_over_capacity=%.3f\n",
        harness.process_bytes, (resident_open - resident_start) / 1024, (resident_full - resident_start) / 1024, used,
        (double)used / (double)payload_capacity);
    harness_close(&harness);
    harness_stop(&harness);
}

int main(int argc, char **argv)
{
    if (argc < 2) {
        fprintf(stderr, "usage: %s run|cancel|memory [name=value ...]\n", argv[0]);
        return 2;
    }
    Params params = parse(argc, argv);
    block_allow_huge_pages((int)params.thp);
    if (strcmp(argv[1], "run") == 0) {
        run(&params);
    } else if (strcmp(argv[1], "cancel") == 0) {
        cancel(&params);
    } else if (strcmp(argv[1], "memory") == 0) {
        memory(&params);
    } else {
        fprintf(stderr, "bench: unknown measurement %s\n", argv[1]);
        return 2;
    }
    return 0;
}
