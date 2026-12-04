#include "stream.h"

#include <stdio.h>
#include <stdlib.h>

#include "clock.h"
#include "gpu.h"

typedef struct Offset {
    int8_t x, y, z;
} Offset;

struct Stream {
    ClWorld *world;
    /* Every chunk offset in the sphere, nearest first. */
    Offset *offsets;
    int offset_count;
    ClChunkPos centre;
    /* Offsets before this are loaded around `centre`. */
    int next;
    bool pool_full;

    /* Slots waiting for a remesh, a ring with the newest dirty in front: an edit's chunks are
       meshed before a streaming backlog, so an edit shows the next frame. */
    uint32_t *ring;
    uint32_t head;
    uint32_t count;
    bool *queued;
    uint32_t *taken;
    uint32_t capacity;
};

static int distance2(Offset o)
{
    return o.x * o.x + o.y * o.y + o.z * o.z;
}

static int by_distance(const void *a, const void *b)
{
    return distance2(*(const Offset *)a) - distance2(*(const Offset *)b);
}

Stream *stream_new(ClWorld *world, int radius, uint32_t chunk_slots)
{
    int side = 2 * radius + 1;
    Stream *s = calloc(1, sizeof *s);
    Offset *offsets = calloc((size_t)side * side * side, sizeof(Offset));
    uint32_t *ring = calloc(chunk_slots, sizeof(uint32_t));
    bool *queued = calloc(chunk_slots, sizeof(bool));
    uint32_t *taken = calloc(chunk_slots, sizeof(uint32_t));
    if (s == NULL || offsets == NULL || ring == NULL || queued == NULL || taken == NULL) {
        fprintf(stderr, "stream: out of memory\n");
        abort();
    }
    *s = (Stream){
        .world = world,
        .offsets = offsets,
        .centre = { INT32_MIN, 0, 0 },
        .ring = ring,
        .queued = queued,
        .taken = taken,
        .capacity = chunk_slots,
    };
    for (int y = -radius; y <= radius; y++) {
        for (int z = -radius; z <= radius; z++) {
            for (int x = -radius; x <= radius; x++) {
                Offset o = { (int8_t)x, (int8_t)y, (int8_t)z };
                if (distance2(o) <= radius * radius) {
                    s->offsets[s->offset_count++] = o;
                }
            }
        }
    }
    qsort(s->offsets, (size_t)s->offset_count, sizeof(Offset), by_distance);
    return s;
}

void stream_free(Stream *s)
{
    if (s != NULL) {
        free(s->offsets);
        free(s->ring);
        free(s->queued);
        free(s->taken);
        free(s);
    }
}

int stream_load(Stream *s, ClChunkPos centre, double budget_us)
{
    if (centre.x != s->centre.x || centre.y != s->centre.y || centre.z != s->centre.z) {
        s->centre = centre;
        s->next = 0;
    }
    double start = clock_us();
    int loaded = 0;
    while (s->next < s->offset_count && !s->pool_full) {
        Offset o = s->offsets[s->next];
        ClChunkPos pos = { centre.x + o.x, centre.y + o.y, centre.z + o.z };
        if (!cl_world_is_loaded(s->world, pos)) {
            if (loaded > 0 && clock_us() - start >= budget_us) {
                break;
            }
            uint32_t slot;
            ClStatus status = cl_world_load_chunk(s->world, pos, &slot);
            if (status == ClStatus_PoolFull) {
                fprintf(stderr, "stream: chunk pool full at %u chunks; streaming stops\n", cl_world_loaded_count(s->world));
                s->pool_full = true;
                break;
            }
            loaded += status == ClStatus_Ok;
        }
        s->next++;
    }
    return loaded;
}

bool stream_settled(const Stream *s)
{
    return s->next == s->offset_count || s->pool_full;
}

/* Puts what the core has made dirty since the last call in front of the queue, in its order. */
static void take_dirty(Stream *s)
{
    uint32_t n = 0;
    for (;;) {
        uint32_t got = cl_world_take_dirty(s->world, s->taken + n, s->capacity - n);
        n += got;
        if (got == 0 || n == s->capacity) {
            break;
        }
    }
    for (uint32_t i = n; i-- > 0;) {
        uint32_t slot = s->taken[i];
        if (!s->queued[slot]) {
            s->queued[slot] = true;
            s->head = (s->head + s->capacity - 1) % s->capacity;
            s->ring[s->head] = slot;
            s->count++;
        }
    }
}

int stream_remesh(Stream *s, double budget_us, double *mesh_us)
{
    take_dirty(s);
    double start = clock_us();
    int meshed = 0;
    *mesh_us = 0.0;
    while (s->count > 0 && (meshed == 0 || clock_us() - start < budget_us)) {
        uint32_t slot = s->ring[s->head];
        const ClVertex *vertices;
        double t = clock_us();
        uint32_t quads = cl_world_mesh(s->world, slot, &vertices);
        *mesh_us += clock_us() - t;
        GpuMeshResult result = gpu_set_mesh(slot, cl_world_chunk_pos(s->world, slot), vertices, quads);
        if (result == GPU_MESH_STAGING_FULL) {
            break;
        }
        if (result == GPU_MESH_POOL_FULL) {
            fprintf(stderr, "stream: GPU page pool full; a chunk mesh is dropped\n");
        }
        s->queued[slot] = false;
        s->head = (s->head + 1) % s->capacity;
        s->count--;
        meshed++;
    }
    return meshed;
}

bool stream_meshed(const Stream *s)
{
    return s->count == 0;
}
