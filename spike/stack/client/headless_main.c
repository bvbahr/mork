/* Headless client: drives the core through the session flow against the given servers.
   Usage: client ADDRESS... (or --panic with the debug API). Exit status 0 only if every
   session checked out. */

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#include "flow.h"
#include "mork_core.h"
#include "platform.h"

/* Shared with the server on purpose: one seed, one digest. */
#define SEED UINT64_C(0x6d6f726b)
#define DIGEST_EDGE 8u
#define WORKER_THREADS 2u
#define PUMP_INTERVAL_MS 1u
#define TIMEOUT_PUMPS 30000

static int run(const char *const *servers, int server_count)
{
    MorkConfig config = { .api_version = MORK_API_VERSION, .worker_threads = WORKER_THREADS };
    MorkFootprint footprint = mork_core_footprint(&config);
    if (footprint.bytes == 0) {
        fprintf(stderr, "core refused the config\n");
        return 1;
    }
    printf("process block %zu bytes, alignment %zu\n", footprint.bytes, footprint.alignment);
    printf("worldgen-digest 0x%016" PRIx64 "\n", mork_core_worldgen_digest(SEED, DIGEST_EDGE));

    void *block = block_alloc(footprint.bytes, footprint.alignment);
    MorkCore *core = block == NULL ? NULL : mork_core_init(block, footprint.bytes, &config);
    if (core == NULL) {
        fprintf(stderr, "core refused the block\n");
        block_free(block);
        return 1;
    }

    Flow flow;
    flow_init(&flow, core, servers, server_count);
    for (int pump = 0; !flow_done(&flow) && pump < TIMEOUT_PUMPS; pump++) {
        mork_core_pump(core);
        flow_step(&flow);
        sleep_ms(PUMP_INTERVAL_MS);
    }
    bool ok = flow_done(&flow) && flow.ok;
    if (!flow_done(&flow)) {
        fprintf(stderr, "timed out in stage %d\n", (int)flow.stage);
    }

    mork_core_shutdown(core);
    block_free(block);
    return ok ? 0 : 1;
}

int main(int argc, char **argv)
{
#ifdef MORK_CORE_DEBUG_API
    if (argc > 1 && strcmp(argv[1], "--panic") == 0) {
        mork_core_debug_panic();
    }
#endif
    if (argc < 2) {
        fprintf(stderr, "usage: %s ADDRESS...\n", argv[0]);
        return 2;
    }
    return run((const char *const *)argv + 1, argc - 1);
}
