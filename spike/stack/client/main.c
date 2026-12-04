/* Headless step-1 client: drives the core through its C API, prints the worldgen digest. */

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#include "block.h"
#include "mork_core.h"

/* Shared with the server on purpose: one seed, one digest. */
#define SEED UINT64_C(0x6d6f726b)
#define DIGEST_EDGE 8u
#define CHUNK_SLOTS 4u
#define PUMPS 5

static int run(void)
{
    MorkConfig config = { .api_version = MORK_API_VERSION, .chunk_slots = CHUNK_SLOTS, .seed = SEED };

    MorkFootprint footprint = mork_core_footprint(&config);
    if (footprint.bytes == 0) {
        fprintf(stderr, "core refused the config\n");
        return 1;
    }
    printf("footprint %zu bytes, alignment %zu\n", footprint.bytes, footprint.alignment);

    void *block = block_alloc(footprint.bytes, footprint.alignment);
    if (block == NULL) {
        fprintf(stderr, "cannot allocate %zu bytes\n", footprint.bytes);
        return 1;
    }
    MorkCore *core = mork_core_init(block, footprint.bytes, &config);
    if (core == NULL) {
        fprintf(stderr, "core refused the block\n");
        block_free(block);
        return 1;
    }

    printf("worldgen-digest 0x%016" PRIx64 "\n", mork_core_worldgen_digest(SEED, DIGEST_EDGE));

    for (int i = 0; i < PUMPS; i++) {
        mork_core_pump(core);
        const MorkView *view = mork_core_view(core);
        printf("pump %d: tick %" PRIu64 ", chunks %" PRIu64 ", latest chunk %zu bytes, first voxel %u\n",
               i + 1, view->tick, view->chunks_generated, view->latest_chunk_len, view->latest_chunk[0]);
    }

    mork_core_shutdown(core);
    block_free(block);
    return 0;
}

int main(int argc, char **argv)
{
#ifdef MORK_CORE_DEBUG_API
    if (argc > 1 && strcmp(argv[1], "--panic") == 0) {
        mork_core_debug_panic();
    }
#else
    (void)argc;
    (void)argv;
#endif
    return run();
}
