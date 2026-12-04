/* Windowed client: the headless flow, shown as text. One core pump per frame.
   Usage: client-window [--shot PATH] ADDRESS...
   With --shot, saves a screenshot once the flow is done, then quits. */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "flow.h"
#include "mork_core.h"
#include "platform.h"
#include "shot.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_log.h"
/* After sokol_gfx.h, which it builds on. */
#include "sokol_debugtext.h"

#define MAX_SERVERS 8
#define WORKER_THREADS 2u
/* Frames the finished flow stays on screen before the shot, so the last state is drawn. */
#define FRAMES_AFTER_DONE 5
#define TEXT_SCALE 0.67f

static const char *const state_names[] = {
    "idle", "connecting", "awaiting session", "loading", "active", "closing", "closed", "refused", "failed",
};

static struct {
    const char *servers[MAX_SERVERS];
    int server_count;
    const char *shot_path;
    void *process_block;
    MorkCore *core;
    Flow flow;
    int frames_after_done;
    bool quit_requested;
} app;

static void init(void)
{
    sg_setup(&(sg_desc){ .environment = sglue_environment(), .logger.func = slog_func });
    sdtx_setup(&(sdtx_desc_t){ .fonts[0] = sdtx_font_kc853(), .logger.func = slog_func });

    MorkConfig config = { .api_version = MORK_API_VERSION, .worker_threads = WORKER_THREADS };
    MorkFootprint footprint = mork_core_footprint(&config);
    app.process_block = block_alloc(footprint.bytes, footprint.alignment);
    app.core = app.process_block == NULL ? NULL : mork_core_init(app.process_block, footprint.bytes, &config);
    if (app.core == NULL) {
        fprintf(stderr, "core refused the process block\n");
        sapp_quit();
        return;
    }
    flow_init(&app.flow, app.core, app.servers, app.server_count);
}

static void draw_text(const MorkView *view)
{
    sdtx_canvas(sapp_widthf() * TEXT_SCALE, sapp_heightf() * TEXT_SCALE);
    sdtx_origin(1.0f, 1.0f);
    sdtx_color3b(255, 255, 255);
    sdtx_printf("mork stack spike: C + sokol client, Rust core over QUIC\n\n");
    sdtx_printf("connection : %s\n", state_names[view->state]);
    sdtx_printf("server     : %s\n",
                app.flow.server_index < app.server_count ? app.servers[app.flow.server_index] : "-");
    sdtx_printf("announced  : chunk_slots %u, actor_slots %u\n", view->announced_chunk_slots,
                view->announced_actor_slots);
    bool all_match = view->digests_checked > 0 && view->digests_matched == view->digests_checked;
    if (all_match) {
        sdtx_color3b(110, 230, 110);
    } else if (view->digests_checked > 0) {
        sdtx_color3b(240, 90, 90);
    }
    sdtx_printf("digests    : %u checked, %u match%s\n", view->digests_checked, view->digests_matched,
                view->digests_checked == 0 ? "" : all_match ? "  MATCH" : "  MISMATCH");
    sdtx_color3b(255, 255, 255);
    sdtx_printf("pumps      : %llu\n\n", (unsigned long long)view->pumps);

    for (int i = 0; flow_log_line(&app.flow, i) != NULL; i++) {
        sdtx_printf("%s\n", flow_log_line(&app.flow, i));
    }
    if (flow_done(&app.flow)) {
        sdtx_color3b(app.flow.ok ? 110 : 240, app.flow.ok ? 230 : 90, app.flow.ok ? 110 : 90);
        sdtx_printf("\nflow %s\n", app.flow.ok ? "complete: all sessions verified" : "FAILED");
    }
}

static void frame(void)
{
    if (app.core == NULL) {
        return;
    }
    mork_core_pump(app.core);
    flow_step(&app.flow);

    sg_begin_pass(&(sg_pass){
        .action = { .colors[0] = { .load_action = SG_LOADACTION_CLEAR, .clear_value = { 0.06f, 0.07f, 0.10f, 1.0f } } },
        .swapchain = sglue_swapchain(),
    });
    draw_text(mork_core_view(app.core));
    sdtx_draw();
    sg_end_pass();

    if (flow_done(&app.flow) && ++app.frames_after_done == FRAMES_AFTER_DONE && app.shot_path != NULL) {
        if (!shot_save(app.shot_path, sapp_width(), sapp_height())) {
            fprintf(stderr, "shot failed\n");
            app.flow.ok = false;
        }
        app.quit_requested = true;
        sapp_request_quit();
    }
    sg_commit();
}

static void cleanup(void)
{
    if (app.core != NULL) {
        mork_core_shutdown(app.core);
    }
    block_free(app.process_block);
    sdtx_shutdown();
    sg_shutdown();
    /* The exit status tells scripts whether the flow held, even though sokol owns main. */
    if (app.core != NULL && (!flow_done(&app.flow) || !app.flow.ok) && app.quit_requested) {
        exit(1);
    }
}

sapp_desc sokol_main(int argc, char *argv[])
{
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--shot") == 0 && i + 1 < argc) {
            app.shot_path = argv[++i];
        } else if (app.server_count < MAX_SERVERS) {
            app.servers[app.server_count++] = argv[i];
        }
    }
    return (sapp_desc){
        .init_cb = init,
        .frame_cb = frame,
        .cleanup_cb = cleanup,
        .width = 1280,
        .height = 720,
        .window_title = "mork stack spike",
        .logger.func = slog_func,
    };
}
