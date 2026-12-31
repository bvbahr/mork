/* The windowed client: the visit, shown as text over the world its session holds, terrain and
   actors. With neither --shot nor --ticks a player plays it: they see from their eyes once they are
   in the world, turn by the mouse once a click hands the window the pointer, break and place the
   block they look at, and the visit stays until they quit. Any
   other run is a scenario's, seen from the camera content scripts, and so is any run of a content
   whose last viewpoint is measured: its window's close ends the visit (measure.h). A scenario's run
   given --eyes sees from the player's eyes all the same, walked and building as --pitch, --hold,
   --pace, --break-every and --place-every say, and shoots the world from them once it has heard its
   ticks. One core pump per frame.
   With --shot PATH it saves a screenshot once the visit is done, then quits.
   It exits 2 on a command line it cannot read, and 1 when the game did not start, as the headless
   client does: at once when the client's content is unusable, else once the player quits the
   screen that says why. 1 too when a shot failed, and with --shot when the visit failed; 0
   otherwise. */

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "actors_scene.h"
#include "beam_exposure.h"
#include "block_mark_render.h"
#include "camera.h"
#include "core_digest.h"
#include "crash_log.h"
#include "daylight.h"
#include "dig.h"
#include "display.h"
#include "dome_render.h"
#include "figures.h"
#include "gl.h"
#include "gpu.h"
#include "haze.h"
#include "kit_keys.h"
#include "launch.h"
#include "light_check.h"
#include "measure.h"
#include "mork_core.h"
#include "mouse.h"
#include "plants_render.h"
#include "platform.h"
#include "report.h"
#include "squares_watch.h"
#include "stretches.h"
#include "screen_text.h"
#include "shot.h"
#include "sky.h"
#include "sokol_app.h"
#include "sokol_gfx.h"
#include "sokol_glue.h"
#include "sokol_log.h"
#include "terrain.h"
#include "ui_window.h"
#include "visit.h"
#include "walk.h"
#include "world_target.h"

/* Frames the finished visit stays on screen before the shot, so the last state is drawn. */
constexpr int FRAMES_AFTER_DONE = 5;
constexpr size_t SHOT_PATH_CAPACITY = 1024;
constexpr size_t PROFILE_PATH_CAPACITY = 1024;
constexpr size_t PROFILE_WHY_BYTES = 1024;
#define DEFAULT_CRASH_LOG "mork-crash.log"
/* What --check-darken scales a part's light by: half, which draws any lit level far below the sim's,
   past the check's tolerance. */
constexpr float CHECK_DARKENED = 0.5f;
/* The most of a judged frame's pixels the check may skip, as too near a voxel's edge or on a side seen
   edge-on, for the frame to pass: the shots skip under 6%, and a frame mostly skipped proves little. */
constexpr uint32_t CHECK_MOST_SKIPPED_PERCENT = 10;

static const char *state_name(MorkConnState state)
{
    switch (state) {
    case MorkConnState_Idle:
        return "idle";
    case MorkConnState_Connecting:
        return "connecting";
    case MorkConnState_Connected:
        return "connected";
    case MorkConnState_Closing:
        return "closing";
    case MorkConnState_Closed:
        return "closed";
    case MorkConnState_Failed:
        return "failed";
    case MorkConnState_Declined:
        return "declined";
    case MorkConnState_Trusting:
        return "trusting";
    case MorkConnState_Untrusted:
        return "untrusted";
    case MorkConnState_Replaced:
        return "replaced";
    case MorkConnState_Forgetting:
        return "forgetting";
    case MorkConnState_Forgotten:
        return "forgotten";
    case MorkConnState_AwaitingContent:
        return "awaiting content";
    }
    return "unknown";
}

static struct {
    Options options;
    MorkSettings settings;
    Host host;
    Visit visit;
    WorldTarget target;
    TerrainRenderer terrain;
    /* What the counted frames drew of cracks. */
    TerrainCrackedSpread cracked;
    /* What the counted frames drew of struck and aimed-at plants. */
    PlantsMarkedSpread marked;
    CarriedLights carried;
    BeamLights beams;
    BlockMarkRenderer block_mark;
    /* Made only where the light's trial has a sky. */
    DomeRenderer dome;
    PlantsRenderer plants;
    BeamExposure exposure;
    BeamCounts drawn_beams;
    CameraPath path;
    Measure measure;
    /* Whether the camera has been in the player's eyes, which is said once. */
    bool in_eyes;
    Camera camera;
    /* Of the view distance the camera sees to, set as it is placed. */
    Fog fog;
    ActorsScene actors;
    /* The unpacked assets the content's actor kinds are loaded from, or nullptr for none. */
    const char *assets_dir;
    Walk walk;
    /* The lines a shuttling walk prints for each stretch of its way (--stretch-over-us). */
    Stretches stretches;
    /* What the walk's frames showed of the client's own squares, watched where the lines are asked for. */
    SquaresWatch squares;
    /* The mode the player moves in as last said (say_mode). */
    MorkMovementMode mode_said;
    /* The turn the mouse asked for since the last frame, which the walk spends on the next. */
    Turn asked_turn;
    /* Whether the pointer was asked for and is not held yet, since when (now_ms), and whether its
       refusal was said (watch_pointer); whether the UI took it from the world, which it then hands
       back (free_pointer_for_ui). */
    struct {
        bool asked;
        uint64_t asked_at_ms;
        bool refusal_said;
        bool lent_to_ui;
    } pointer;
    Dig dig;
    bool content_failed;
    bool world_failed;
    bool actors_failed;
    UiWindow ui;
    bool ui_failed;
    /* Frames begun, and when the last one began. */
    uint64_t frames;
    uint64_t frame_start_ns;
    /* Settled-window state (--settle): whether the clear at the first frame after visit.settled has
       run, the frame count at that clear, and the refetch totals snapped there. */
    bool settle_cleared;
    uint64_t counted_from;
    uint64_t settle_refetches;
    uint64_t settle_column_refetches;
    uint64_t settle_digests_differing;
    int frames_after_done;
    /* Whether the shot --eyes asks for is saved, and when the player last asked for a build, in ms. */
    bool eyes_shot;
    uint64_t built_ms;
    /* When a shot from the eyes was first due but for a strike, in ms; 0 before. */
    uint64_t heard_ms;
    bool shot_failed;
    /* A check run's light check (--check-light): its readback, and while `waiting`, the viewpoint whose
       shot waits at it for a frame the core judges, with the frames it has waited and the time judging
       them took. */
    struct {
        LightCheck readback;
        bool waiting;
        int32_t viewpoint;
        uint32_t frames;
        uint64_t judging_ns;
    } check;
    bool core_failed;
    /* A rejoin the view settings pane's close asked for: `due` until the next frame begins it, and `held`
       until the player is placed again, the camera staying where their eyes were and `mode` the one they
       moved in. `count_anew` once the ending session's profile is written, for the next frame to start the
       timings over. */
    struct {
        bool due;
        bool held;
        bool count_anew;
        MorkMovementMode mode;
        /* Those `--rejoins` asks for that are not begun yet, and of the one under way the frames since its
           session ended, `watching` until the block is given back: what a frame waited for it shows in them. */
        uint32_t left;
        bool watching;
        uint32_t frames;
        uint64_t worst_ns;
        /* When the ending session's profile had been written, which the first of those frames waited for too. */
        uint64_t written_ns;
    } rejoin;
    /* The parts of the light's trial that are on, as MORK_LIGHT says. */
    DaylightLook light;
    /* Whether the player asked for a profile, which the frame writes once it is counted. */
    bool profile_asked;
    /* The debug text: what it shows, when its cadence last came round (0 before) and whether it is
       due before its time, as when the level changed; the figures' lines made then; and what became
       of the last profile, said until `profile_until_ns`. */
    struct {
        MorkDebugLevel level;
        uint64_t made_ns;
        bool due;
        FigureLines compact;
        FigureLines table;
        char profile[SCREEN_TEXT_LINE_BYTES];
        uint64_t profile_until_ns;
    } debug;
} app;

/* How the world's pipelines for `part` are made: for a check run, writing the check's target, that
   part's light darkened where --check-darken names it. */
static LightCheckShading check_shading(CheckDarken part)
{
    bool darkened = app.options.check_darken == part;
    return (LightCheckShading){
        .on = app.options.check_light, .darken = darkened ? CHECK_DARKENED : 1.0f, .look = app.light,
    };
}

/* The world's target, terrain and camera, in the colours of the held content's blocks. False, after
   saying why, when it cannot. */
static bool open_world(void)
{
    const MorkViewSettings *view = &app.settings.view;
    camera_path_init(&app.path, view);
    measure_init(&app.measure, view);
    bool checked = app.options.check_light;
    return world_target_init(&app.target, view, &app.light, checked)
        && terrain_init(&app.terrain, view, app.host.content, &app.ui.look.cracks,
                        check_shading(CHECK_DARKEN_TERRAIN))
        && carried_init(&app.carried) && beams_init(&app.beams) && block_mark_init(&app.block_mark)
        && (!app.light.sky || dome_init(&app.dome, &app.light, checked))
        && plants_render_init(&app.plants, view, &app.ui.look, check_shading(CHECK_DARKEN_PLANTS),
                              app.host.content != nullptr && app.host.content->worldgen.faceted != 0)
        && (!checked || light_check_init(&app.check.readback, view->render_width * view->render_height));
}

/* The visit's content stage: holds the server's content in place of the client's, with the same
   asset folder, and colours the world and kinds the crowd by it. */
static bool hold_content(void *context, MorkContentIdentity identity, MorkDecline *decline, char *why,
                         size_t why_bytes)
{
    (void)context;
    if (!host_hold_content(&app.host, &app.options, app.assets_dir, identity, decline, why, why_bytes)) {
        return false;
    }
    if (app.host.content->worldgen.faceted != 0 && !plants_render_open(&app.plants)) {
        /* Given back, or the next join would find it held and not ask for its plants. */
        if (host_release_content(&app.host, why, why_bytes)) {
            snprintf(why, why_bytes, "its plants cannot be drawn here");
        }
        return false;
    }
    terrain_recolour(&app.terrain, &app.settings.view, app.host.content);
    actors_scene_rekind(&app.actors, app.host.content);
    plants_render_reset(&app.plants);
    return true;
}

/* The visit's store of a session: the terrain's, at the size the session was planned. */
static bool hold_store(void *context, const MorkSessionSpec *session, uint64_t *bytes)
{
    (void)context;
    if (app.options.refuse_store) {
        app.options.refuse_store = false;
        return false;
    }
    return terrain_hold(&app.terrain, session, bytes);
}

static bool draws_actors(void);

/* The visit's count of what the client holds for the actors of a session, and its hold of them: none of a client that
   draws no actor. */
static bool count_actors(void *context, MorkSessionLimits *limits, uint64_t *held)
{
    (void)context;
    return !draws_actors() || actors_scene_limits(&app.actors, limits, held);
}

static bool hold_actors(void *context, uint32_t slots)
{
    (void)context;
    return !draws_actors() || actors_scene_hold(&app.actors, slots);
}

/* Whether the session holds a table of actors this client draws: its own crowd or the server's players, which init
   leaves of the tuning only when the client has the assets to draw them. */
static bool draws_actors(void)
{
    return app.settings.tuning.actors != 0 || app.settings.tuning.remote_actors != 0;
}

/* The buffers sokol_imgui makes: its vertices, its indices and its staging. */
constexpr int UI_GPU_BUFFERS = 3;

/* The GPU buffer pool the client's renderers need at most, which sokol's default of 128 does not hold
   once the actors have all their kinds at all their levels. */
constexpr int GPU_BUFFER_POOL = ACTORS_GPU_BUFFERS + TERRAIN_GPU_BUFFERS + BEAMS_GPU_BUFFERS + CARRIED_GPU_BUFFERS
                              + PLANTS_GPU_BUFFERS + UI_GPU_BUFFERS;

/* Tells the player, in the log and once they hold a session, when their view settings file could not be read. */
static void say_view_settings_fault(MorkCore *core)
{
    char why[PROFILE_WHY_BYTES] = "";
    if (mork_core_view_settings_fault(core, why, sizeof why) != MorkResult_Ok || why[0] == '\0') {
        return;
    }
    fprintf(stderr, "view settings: not read, so the defaults are used: %s\n", why);
    ui_window_view_settings_trouble(&app.ui, UI_SETTINGS_UNREAD, why);
}

static void init(void)
{
    /* What the window and its graphics context took, apart from the rest of the first frame. First in
       init, as the first-frame budget leaves out the span from launch-to-main-end to here
       (tools/harness/src/trial/logs.rs own_first_frame). */
    report_launch_mark("launch-to-init");
    sg_setup(&(sg_desc){
        .environment = sglue_environment(),
        .buffer_pool_size = GPU_BUFFER_POOL,
        .logger.func = slog_func,
    });
    gpu_report();
    display_report();
    if (!gl_load()) {
        app.world_failed = true;
        sapp_quit();
        return;
    }
    gpu_timer_init();
    /* The UI first, which needs no core, so that it can tell the player why the core did not start. */
    if (!ui_window_open(&app.ui, &app.options, &app.settings)) {
        app.ui_failed = true;
        sapp_quit();
        return;
    }
    HostFailure failure;
    if (!host_open(&app.host, &app.options, &app.settings, &failure)) {
        ui_window_show_not_started(&app.ui, &failure, app.settings.start_failure_texts, app.options.player_dir);
        return;
    }
    say_view_settings_fault(app.host.core);
    /* The content is loaded before the visit connects, with the kinds when actors are drawn: a client
       that cannot show them has none in its session. */
    uint32_t crowd = app.settings.tuning.actors;
    uint32_t remotes = app.settings.tuning.remote_actors;
    const char *assets_dir = nullptr;
    if (!actors_scene_assets(&app.options, crowd != 0 || remotes != 0, &assets_dir)
        || !host_load_content(&app.host, &app.options, assets_dir, &failure)) {
        if (failure.kind != MorkStartFailure_None) {
            /* A cache that cannot be written is the player's to mend: the core is closed, so the
               window says why it did not start, as for a failure of host_open. */
            host_close(&app.host);
            ui_window_show_not_started(&app.ui, &failure, app.settings.start_failure_texts, app.options.player_dir);
            return;
        }
        app.content_failed = true;
        sapp_quit();
        return;
    }
    app.assets_dir = assets_dir;
    if (assets_dir == nullptr) {
        crowd = 0;
        remotes = 0;
    }
    /* The session asks for what this client kept: with no assets it draws no actor, so a server announcing any
       is no reason to decline it. */
    app.settings.tuning.actors = crowd;
    app.settings.tuning.remote_actors = remotes;
    uint64_t building_ns = now_ns();
    if (!open_world()) {
        app.world_failed = true;
        sapp_quit();
        return;
    }
    if (draws_actors()
        && !actors_scene_init(&app.actors, app.host.core, crowd, app.host.content, &app.settings.view,
                              check_shading(CHECK_DARKEN_ACTORS))) {
        app.actors_failed = true;
        sapp_quit();
        return;
    }
    /* The world's and the actors' targets, pipelines, shaders and assets, apart from the content. */
    report_mark("scene-build", building_ns);
    walk_init(&app.walk, app.settings.turn_rate, app.settings.hold_ms);
    dig_script(&app.dig, &app.walk, app.options.break_every, app.options.place_every);
    /* As the headless client's: a pitch given holds over a builder's, and keys are held from once
       the player stands. */
    bool builds = app.options.break_every != 0 || app.options.place_every != 0;
    if (app.options.pitch_given || !builds) {
        walk_pitch(&app.walk, app.options.pitch_turns);
    }
    walk_pace(&app.walk, app.options.pace);
    walk_script(&app.walk, app.options.held_keys);
    walk_shuttle(&app.walk, (float)app.options.shuttle_m);
    app.rejoin.left = app.options.rejoins;
    app.stretches.over_ns = (uint64_t)app.options.stretch_over_us * 1000;
    if (app.options.hand_given) {
        walk_hand(&app.walk, app.options.hand);
    }
    VisitDrawing drawing = { .store = hold_store,
                             .actor_bytes = count_actors,
                             .actors = hold_actors,
                             .limits = {
                                 .client_bytes_per_page = terrain_page_bytes(),
                                 .client_bytes_per_chunk = terrain_chunk_bytes(),
                                 .gpu_mesh_pages = terrain_most_pages(),
                                 .least_horizontal_m = MORK_MIN_RENDERED_VIEW_METRES,
                             } };
    visit_init(&app.visit, app.host.core, app.options.address, visit_ticks(&app.options, &app.settings),
               &app.settings, true, app.options.settle, hold_content, nullptr, &drawing);
    /* What the client's own start took on top: the graphics setup, the content, the world's and the
       actors' pipelines and shaders. The rest, to the first frame, is that frame's. */
    report_launch_mark("launch-to-init-end");
}

/* The visit's state lines: what it is connected to, what it has heard, the in-game time and what it
   holds and draws. */
static void draw_state(ScreenText *text, const MorkView *view)
{
    screen_text_line(text, "mork: C + sokol client, Rust core over QUIC");
    screen_text_gap(text);
    screen_text_line(text, "connection : %s", state_name(view->state));
    screen_text_line(text, "server     : %s, %" PRIu32 " ticks a second", app.options.address, view->server_tick_hz);
    screen_text_line(text, "ticks      : %" PRIu64 " heard, up to %" PRIu64, view->ticks_received,
                     view->last_server_tick);
    /* The sky is of the clock's tick, so the clock beside the ticks heard says how stale it is. */
    const MorkSky *sky = &view->sky;
    uint32_t minutes = sky->ms_of_day / 60000;
    screen_text_line(text, "time       : day %" PRIu64 " %02" PRIu32 ":%02" PRIu32 " at tick %" PRIu64
                     ", sky level %" PRIu32 ".%03" PRIu32, sky->day, minutes / 60, minutes % 60, view->clock_tick,
                     sky->level_thousandths / 1000, sky->level_thousandths % 1000);
    screen_text_line(text, "chunks     : %" PRIu32 " held of %" PRIu32 " wanted", view->world.chunks_resident,
                     view->world.chunks_wanted);
    screen_text_line(text, "terrain    : %" PRIu32 " runs drawn, %" PRIu64 " meshes found no pages, %" PRIu64
                     " slants shut to beams", terrain_cull_runs(&app.terrain.cull), view->workers.out_of_pages,
                     view->workers.slants_shut);
    screen_text_line(text, "actors     : %" PRIu32, app.actors.crowd_count);
    screen_text_line(text, "link       : %" PRIu64 " bytes sent, %" PRIu64 " received, %" PRIu64 " dropped",
                     view->link.bytes_sent, view->link.bytes_received, view->link.datagrams_dropped);
    const MorkPrediction *walk = &view->prediction;
    screen_text_line(text, "walk       : round trip %" PRIu64 " ms, inputs %" PRIu32 " ticks ahead, %" PRIu64
                     " replays compared, %" PRIu64 " corrected, the server's pose shown %" PRIu64 " times",
                     walk->rtt_ns / NANOS_PER_MILLI, walk->lead_ticks, walk->counts.comparable,
                     walk->counts.corrections, walk->counts.fallbacks_entered);
    const MorkBuildCounts *builds = &walk->builds;
    const MorkBuildRollup *rollup = &walk->builds_rollup;
    screen_text_line(text, "builds     : %" PRIu64 " sent (%" PRIu64 " landed, %" PRIu64 " denied, %" PRIu64
                     " unjudged), %" PRIu64 " rollbacks, %" PRIu64 " mispredicted, %" PRIu64 " missed, %" PRIu32
                     " pending, %" PRIu32 " slots peak, %" PRIu64 " waits (max %" PRIu64 " us)",
                     builds->sent, builds->judged_landed, rollup->judged_denied, rollup->unjudged, builds->rollbacks,
                     rollup->mispredicted, builds->missed, walk->pending_builds, builds->shown_slots_high_water,
                     builds->shown_slot_waits, builds->shown_slot_wait_ns_max / NANOS_PER_MICRO);
}

/* Lines as the cadence last made them. */
static void draw_lines(ScreenText *text, const FigureLines *lines)
{
    for (int i = 0; i < lines->count; i++) {
        screen_text_line(text, "%s", lines->line[i]);
    }
}

/* A gap before a block of the text when another is above it. */
static void block_gap(ScreenText *text, bool *above)
{
    if (*above) {
        screen_text_gap(text);
    }
    *above = true;
}

/* The debug text over the world at its level, in the frame ui_window_update began: the state lines,
   the figures as the cadence last made them, and the visit's log, which gives way to the table, so
   that the state lines and the table fit the window together. Whatever the level, a profile just
   written is said, and so is a failed visit. */
static void draw_text(const MorkView *view, uint64_t now)
{
    ScreenText text = screen_text_begin(&app.ui.look);
    MorkDebugLevel level = app.debug.level;
    bool state = debug_level_shows_state(level);
    bool above = false;
    if (state) {
        draw_state(&text, view);
        above = true;
    }
    if (debug_level_shows_compact(level) || debug_level_shows_table(level)) {
        block_gap(&text, &above);
        draw_lines(&text, debug_level_shows_table(level) ? &app.debug.table : &app.debug.compact);
    }
    if (debug_level_shows_log(level)) {
        block_gap(&text, &above);
        for (int i = 0; visit_log_shown(&app.visit.log, i) != nullptr; i++) {
            screen_text_line(&text, "%s", visit_log_shown(&app.visit.log, i));
        }
    }
    if (now < app.debug.profile_until_ns) {
        block_gap(&text, &above);
        screen_text_line(&text, "%s", app.debug.profile);
    }
    if (visit_done(&app.visit) && (state || !app.visit.ok)) {
        block_gap(&text, &above);
        screen_text_colour(&text, app.visit.ok ? app.ui.look.visit_complete_colour : app.ui.look.visit_failed_colour);
        screen_text_line(&text, "visit %s", app.visit.ok ? "complete" : "FAILED");
    }
}

/* Whether the run is for play: the command line asks for it (options_for_play), and the content
   measures no viewpoint, which only a scenario's camera flies to. */
static bool for_play(void)
{
    return options_for_play(&app.options) && !app.settings.view.measured;
}

/* Whether the camera is the player's eyes once the player is in the world: in a run for play, and in
   a scenario's given --eyes, unless the content measures a viewpoint. */
static bool sees_from_eyes(void)
{
    return (options_for_play(&app.options) || app.options.eyes_shot_path != nullptr) && !app.settings.view.measured;
}

/* Whether the camera holds the content's last viewpoint, where it stays. */
static bool at_last_viewpoint(void)
{
    return app.path.started && !app.path.travelling
        && app.path.at + 1 == app.settings.view.viewpoint_count;
}

/* Whether the player is in the world the session holds, to walk and to build in. */
static bool playing(const MorkView *view)
{
    return app.visit.stage == VISIT_LISTEN && view->player.tick > 0;
}

/* Whether the look's crosshair stands where the eyes aim, and its mark on the block aimed at. */
static bool aiming(const MorkView *view)
{
    return sees_from_eyes() && playing(view);
}

/* The look's crosshair, where the eyes aim, in its colour for whether a block is in reach. */
static void draw_crosshair(void)
{
    screen_text_crosshair(&app.ui.look, app.dig.aim.hits);
}

/* Says where the player is at one end of a rejoin, in metres. */
static void say_position(const char *what, const MorkPosition *position)
{
    double metres[3];
    for (int axis = 0; axis < 3; axis++) {
        metres[axis] = (double)position->chunk[axis] * MORK_CHUNK_EDGE_METRES + (double)position->offset[axis];
    }
    printf("%s %.2f %.2f %.2f\n", what, metres[0], metres[1], metres[2]);
    fflush(stdout);
}

/* The camera of a run for play in the player's eyes once the player is in the world, and of any
   other run where its path is: it holds the first viewpoint until every chunk is in, then flies.
   Until the player is in, a played camera holds the first viewpoint, and keeps its lens after.
   Sets `*ended` to the viewpoint whose hold ends with this frame, or to -1. */
static bool place_camera(const MorkView *view, int32_t *ended)
{
    *ended = -1;
    /* On either route the camera takes, before its cull. */
    uint32_t seen_m = view->view_distance_m.horizontal;
    app.fog = see_to(&app.settings.view, seen_m, haze_fog_start(&app.light, seen_m, view->fog_start_m), &app.camera);
    /* A rejoining player's next session looks from here, where they are placed again. */
    if (app.rejoin.held) {
        return true;
    }
    if (sees_from_eyes() && view->player.tick > 0) {
        if (!app.in_eyes) {
            app.in_eyes = true;
            printf("camera: the player's eyes\n");
            say_position("player: first placed at", &view->player.position);
        }
        const MorkHabitus *habitus = &app.host.content->habitus.habitus[app.host.content->habitus.player];
        return camera_on_player(&app.camera, &view->player, habitus->eye_height, walk_yaw_radians(&app.walk),
                                walk_pitch_radians(&app.walk));
    }
    uint64_t now = now_ms();
    if (!sees_from_eyes() && app.visit.playable && !app.path.started) {
        camera_path_start(&app.path, now);
    }
    return camera_path_step(&app.path, now, &app.camera, ended);
}

/* Whether the visit keeps its session while the camera flies its path to the viewpoint shots asked for, as
   shown() waits for them: the actors are placed from the camera's eye by the session's pump, so a path flown
   on after the session ended would show every later viewpoint the actors where the last pump placed them
   about the eye of that frame; and a check run's light check judges each shot against the session's
   world. A run that asks for no viewpoint shots ends its visit as before. */
static bool stays_for_path(void)
{
    bool faceted = app.host.content != nullptr && app.host.content->worldgen.faceted != 0;
    return app.options.viewpoint_shots_dir != nullptr && (draws_actors() || app.options.check_light || faceted)
        && (!camera_path_done(&app.path) || app.check.waiting);
}

/* Whether the camera is at a viewpoint that shows the world without its actors, for the picture beside it that has them
   (the light's trial, never merged): one whose name ends so. */
static bool bare_viewpoint(void)
{
    constexpr char END[] = "-bare";
    if (!app.path.started || app.path.at >= app.settings.view.viewpoint_count) {
        return false;
    }
    const char *name = app.settings.view.viewpoints[app.path.at].name;
    size_t length = strlen(name);
    return length >= sizeof END - 1 && strcmp(name + length - (sizeof END - 1), END) == 0;
}

/* Whether this is a check run that keeps what it reads (check_dump). */
static bool keeps_checks(void)
{
    return app.options.check_light && getenv("MORK_CHECK_DUMP") != nullptr;
}

/* The actors while the visit's session holds them, standing on the visit's centre chunk. With the
   camera in the player's eyes, the player's own is drawn as seen from them: its body below the
   camera, facing and looking as the camera does. */
static bool update_actors(const MorkView *view)
{
    if (!draws_actors() || app.visit.stage != VISIT_LISTEN) {
        return true;
    }
    MorkPosition corner = { .chunk = { app.settings.visit_centre[0], app.settings.visit_centre[1],
                                       app.settings.visit_centre[2] } };
    bool in_eyes = sees_from_eyes() && view->player.tick > 0;
    MorkFirstPersonEye eye = { .position = app.camera.eye,
                               .yaw = walk_yaw_radians(&app.walk),
                               .pitch = walk_pitch_radians(&app.walk) };
    /* A check run that keeps what it reads holds the figures still, so that two such runs show the same ones (the light's
       trial, never merged). */
    float passed = keeps_checks() ? 0.0f : (float)sapp_frame_duration();
    return actors_scene_update(&app.actors, corner, passed, &app.camera.eye, in_eyes ? &eye : nullptr);
}

static_assert((int)MorkHeldKey_W == SAPP_KEYCODE_W && (int)MorkHeldKey_A == SAPP_KEYCODE_A
                  && (int)MorkHeldKey_S == SAPP_KEYCODE_S && (int)MorkHeldKey_D == SAPP_KEYCODE_D
                  && (int)MorkHeldKey_C == SAPP_KEYCODE_C && (int)MorkHeldKey_F == SAPP_KEYCODE_F
                  && (int)MorkHeldKey_Space == SAPP_KEYCODE_SPACE && (int)MorkHeldKey_Left == SAPP_KEYCODE_LEFT
                  && (int)MorkHeldKey_Right == SAPP_KEYCODE_RIGHT && (int)MorkHeldKey_Up == SAPP_KEYCODE_UP
                  && (int)MorkHeldKey_Down == SAPP_KEYCODE_DOWN && (int)MorkHeldKey_Escape == SAPP_KEYCODE_ESCAPE,
              "the held keys' codes are sokol's");

static void walk_event(const sapp_event *event)
{
    bool down = event->type == SAPP_EVENTTYPE_KEY_DOWN;
    if (!down && event->type != SAPP_EVENTTYPE_KEY_UP) {
        return;
    }
    walk_code_event(&app.walk, (uint32_t)event->key_code, down, event->key_repeat, now_ms());
}

/* The key that hands the pointer back from the world, held from content's controls as the walking
   keys are (MorkHeldKey; B-VXMLRC5DXCKQLQL7). */
constexpr MorkHeldKey FREE_POINTER_KEY = MorkHeldKey_Escape;

/* Milliseconds a pointer asked for may take to be held: sokol takes it at the end of the frame it was
   asked for in, and retries each frame after while the platform refuses it. */
constexpr uint64_t POINTER_HOLD_MS = 500;

/* Asks for the pointer for the world, and watches that the window comes to hold it (watch_pointer):
   from the first click while it is not held, so that clicking on does not put the watch off. */
static void take_pointer(void)
{
    sapp_lock_mouse(true);
    if (!app.pointer.asked) {
        app.pointer.asked = true;
        app.pointer.asked_at_ms = now_ms();
    }
}

static void free_pointer(void)
{
    sapp_lock_mouse(false);
    app.pointer.asked = false;
    dig_cancel(&app.dig, &app.walk);
}

/* The pointer in a run for play. A click takes it for the world, and does nothing else, so that the
   click that takes it breaks nothing; held, it is hidden and its movement asks for a turn, which
   the frame hands the walk with its turn keys' (play_step), until the free key frees it or the
   window's focus goes elsewhere, which frees it for good rather than until the focus comes back; a
   screen with buttons frees it too (free_pointer_for_ui). The free key is taken whether or not the
   pointer is held. True when the event was the pointer's alone. */
static bool pointer_event(const sapp_event *event)
{
    if (!for_play()) {
        return false;
    }
    switch (event->type) {
    case SAPP_EVENTTYPE_MOUSE_DOWN:
        if (sapp_mouse_locked()) {
            return false;
        }
        take_pointer();
        return true;
    case SAPP_EVENTTYPE_MOUSE_MOVE:
        if (sapp_mouse_locked()) {
            app.asked_turn =
                turn_add(app.asked_turn, mouse_turn(&app.settings.mouse, event->mouse_dx, event->mouse_dy));
        }
        return true;
    case SAPP_EVENTTYPE_KEY_DOWN:
        switch (mouse_key_down((uint32_t)event->key_code, (uint32_t)FREE_POINTER_KEY, event->key_repeat)) {
        case MOUSE_KEY_FREE:
            free_pointer();
            return true;
        case MOUSE_KEY_HELD:
            return true;
        case MOUSE_KEY_PASS:
            break;
        }
        return false;
    case SAPP_EVENTTYPE_UNFOCUSED:
        free_pointer();
        app.pointer.lent_to_ui = false;
        return true;
    default:
        return false;
    }
}

/* A screen with controls, or the devtools panel, takes the pointer back from the world in a run for
   play: the player needs it to press them, and the clicks go to the screen, so none takes it again
   while it is up. A pointer the world held is handed back as the screen goes, so that closing the
   panel from the keyboard leaves the mouse looking as it did. */
static void free_pointer_for_ui(void)
{
    if (!for_play()) {
        return;
    }
    bool held = ui_window_holds_input(&app.ui);
    if (held && sapp_mouse_locked()) {
        app.pointer.lent_to_ui = true;
    }
    if (held) {
        free_pointer();
    } else if (app.pointer.lent_to_ui) {
        app.pointer.lent_to_ui = false;
        take_pointer();
    }
}

/* Says once on stderr when a pointer asked for is still not held `POINTER_HOLD_MS` later: the
   platform refused it (another program holds the pointer, or the session lets none take it), so
   the mouse turns nothing and each click asks for it again rather than breaking or placing. */
static void watch_pointer(void)
{
    if (!app.pointer.asked) {
        return;
    }
    if (sapp_mouse_locked()) {
        app.pointer.asked = false;
        return;
    }
    if (now_ms() - app.pointer.asked_at_ms < POINTER_HOLD_MS) {
        return;
    }
    app.pointer.asked = false;
    if (!app.pointer.refusal_said) {
        app.pointer.refusal_said = true;
        fprintf(stderr, "pointer: asked for %" PRIu64 " ms ago and not held: the mouse turns nothing, and each click"
                        " asks for it again\n", POINTER_HOLD_MS);
    }
}

/* The settings' key codes are sokol's, which the core names keys by (`content::key_code`). */
static_assert(SAPP_KEYCODE_0 == '0' && SAPP_KEYCODE_9 == '9' && SAPP_KEYCODE_A == 'A' && SAPP_KEYCODE_Z == 'Z',
              "a digit's and a letter's key code is the character it types");
static_assert(SAPP_KEYCODE_F1 == 290 && SAPP_KEYCODE_F12 == SAPP_KEYCODE_F1 + 11,
              "the function keys' codes run from F1's 290 in order");

/* A kit slot's key takes the slot into the hand; walk_step drops it if the kit of the world played lacks
   the slot. No content is read here: a key may come while none is held. */
static void hand_event(const sapp_event *event)
{
    if (event->type != SAPP_EVENTTYPE_KEY_DOWN || event->key_repeat) {
        return;
    }
    uint8_t slot = 0;
    if (kit_key_slot(app.settings.kit_slot_keys, (uint32_t)event->key_code, &slot)) {
        walk_hand(&app.walk, slot);
    }
}

/* The mouse breaks and places at what the eyes aim at, in a run for play, which sees through them,
   once the world holds the pointer (pointer_event). */
static void dig_event(const sapp_event *event)
{
    if (!for_play()) {
        return;
    }
    if (event->type == SAPP_EVENTTYPE_MOUSE_DOWN) {
        if (event->mouse_button == SAPP_MOUSEBUTTON_LEFT) {
            dig_break_press(&app.dig, true);
        } else if (event->mouse_button == SAPP_MOUSEBUTTON_RIGHT) {
            dig_want(&app.dig, DIG_PLACE);
        }
    } else if (event->type == SAPP_EVENTTYPE_MOUSE_UP && event->mouse_button == SAPP_MOUSEBUTTON_LEFT) {
        dig_break_press(&app.dig, false);
    }
}

/* The player's controls for the frame: the build it asked for and the input that carries it, the walk
   spending the turn the mouse asked for since the last frame, as the turn keys' is spent. */
static bool play_controls(MorkCore *core, const MorkView *view)
{
    Turn turn = app.asked_turn;
    app.asked_turn = (Turn){};
    float dt = (float)sapp_frame_duration();
    uint64_t now = now_ms();
    walk_bar_script(&app.walk, app.options.settle && !app.settle_cleared);
    if (!playing(view) || (app.options.settle && !app.settle_cleared)) {
        dig_rest(&app.dig);
        return walk_step(&app.walk, core, view, app.host.content, turn, dt, now);
    }
    uint64_t asked = app.dig.asked;
    bool stepped = dig_step(&app.dig, &app.walk, core, view, app.host.content, turn, dt, now);
    if (app.dig.asked != asked) {
        app.built_ms = now;
    }
    return stepped;
}

/* The player's part of the frame. What it costs, the core's replay of the player's steps among it, is
   charged to the system that drives the player's own actor. */
static bool play_step(MorkCore *core, const MorkView *view)
{
    CpuScope scope = cpu_scope_begin();
    bool stepped = play_controls(core, view);
    cpu_scope_end(core, MorkTiming_ActorsScript, scope);
    return stepped;
}

/* The world target's width over its height. */
static float world_aspect(void)
{
    return (float)app.target.width / (float)app.target.height;
}

/* The frame's changes to the world on the GPU, outside any pass: the terrain's pages and the
   carried lights while a session holds them, the terrain seen from this frame's camera, then the
   actors'. The terrain step is timed whole, as its budget holds it, and its pages and its cull
   apart, so a run names which of them a step over its budget spent on; the actors' step is a system
   of its own, under the same budget. */
static bool upload_world(MorkCore *core)
{
    gpu_span_begin(GPU_SPAN_UPLOAD);
    bool uploaded = true;
    CpuScope terrain = cpu_scope_begin();
    if (app.visit.stage == VISIT_LISTEN) {
        /* A run's own cracks (--cracks), given anew each frame, as one not told again goes. */
        if (app.options.crack_count > 0
            && mork_core_show_cracks(core, app.options.cracks, app.options.crack_count) != MorkResult_Ok) {
            fprintf(stderr, "the core would not take the run's cracks\n");
            uploaded = false;
        }
        if (app.options.struck_count > 0
            && mork_core_show_struck_plants(core, app.options.struck, app.options.struck_count) != MorkResult_Ok) {
            fprintf(stderr, "the core would not take the run's struck plants\n");
            uploaded = false;
        }
        app.plants.scene.has_shown_aim = app.options.has_aimed_plant;
        app.plants.scene.shown_aim = app.options.aimed_plant;
        app.plants.scene.leave_out_glow = app.options.check_darken == CHECK_DARKEN_PLANTS_LAMP;
        CpuScope pages = cpu_scope_begin();
        uploaded = terrain_upload(&app.terrain, core) && uploaded;
        cpu_scope_end(core, MorkTiming_TerrainPages, pages);
        uploaded = uploaded && carried_upload(&app.carried, &app.beams, core);
    }
    CpuScope cull = cpu_scope_begin();
    terrain_cull(&app.terrain, &app.camera, world_aspect());
    cpu_scope_end(core, MorkTiming_TerrainCull, cull);
    cpu_scope_end(core, MorkTiming_TerrainUpload, terrain);
    bool faceted = app.host.content != nullptr && app.host.content->worldgen.faceted != 0;
    uploaded = plants_render_upload(&app.plants, core, &app.camera, world_aspect(), faceted,
                                    app.visit.stage == VISIT_LISTEN)
            && uploaded;
    CpuScope actors = cpu_scope_begin();
    uploaded = actors_scene_upload(&app.actors, &app.camera, world_aspect(), app.beams.live) && uploaded;
    cpu_scope_end(core, MorkTiming_ActorsUpload, actors);
    if (app.measure.stage == MEASURE_OPEN) {
        uploaded = actors_scene_window_frame(&app.actors, &app.camera.eye) && uploaded;
    }
    gpu_span_end(GPU_SPAN_UPLOAD);
    return uploaded;
}

/* Whether a check run that keeps what it reads has no use for this frame's world, as it judges and shoots none but a
   settled one it waits for (the light's trial, never merged). Drawing without a GPU is most of such a run's work. */
static bool world_unseen(const MorkView *view)
{
    return keeps_checks() && !(app.check.waiting && view->settled);
}

/* The world under the sky of `view`'s clock: its backdrop, fog and light, and the carried lights
   this frame's camera may see. The actors go first, as they stand in front of the terrain far more
   often than behind it, so that the depth test hides the terrain behind them before its fragments,
   the dearer ones under a carried light, are shaded; the terrain's depth test keeps the actors in
   front where the two meet, as drawing them last did. The mark on the block aimed at goes last, over
   the block. The trial's sky comes right after the terrain, behind all of it. */
static void draw_world(const MorkView *view, const BeamUniforms *beamed)
{
    const MorkViewSettings *settings = &app.settings.view;
    SkyUniforms sky = sky_uniforms(&view->sky, settings->max_light);
    Dome dome = {};
    if (app.light.sky) {
        dome = dome_at(app.light.state, view->sky.ms_of_day);
    }
    if (app.light.haze) {
        haze_put(&sky, &app.light, &dome.uniforms);
    }
    ShadeUniforms day = {};
    if (app.light.shade) {
        day = daylight_shade(&app.light, view->sky.ms_of_day, settings->light_faces, settings->max_light);
    }
    const ShadeUniforms *shade = app.light.shade ? &day : nullptr;
    float aspect = world_aspect();
    CarriedUniforms carried = carried_seen(&app.carried, &app.camera, aspect);
    app.terrain.light.fog = app.actors.renderer.lighting.fog = app.plants.lighting.fog = app.fog;
    world_target_begin(&app.target, (sg_color){ sky.sky[0], sky.sky[1], sky.sky[2], 1.0f });
    if (world_unseen(view)) {
        sg_end_pass();
        return;
    }
    if (!bare_viewpoint()) {
        actors_scene_draw(&app.actors, &app.camera, aspect, &sky, &app.carried, &carried, &app.beams, beamed,
                          app.light.figures ? shade : nullptr);
    }
    static const BeamUniforms NO_BEAMS;
    const BeamUniforms *on_plants = app.options.check_darken == CHECK_DARKEN_PLANTS_BEAM ? &NO_BEAMS : beamed;
    gpu_span_begin(GPU_SPAN_LAND);
    plants_marked_count(&app.marked, plants_render_draw(&app.plants, &app.camera, aspect, (float)app.target.height, &sky,
                                                        &app.carried, &carried, &app.beams, on_plants, shade));
    gpu_span_begin(GPU_SPAN_TERRAIN);
    terrain_cracked_count(&app.cracked,
                          terrain_draw(&app.terrain, &app.camera, aspect, &sky, &app.carried, &carried, &app.beams,
                                       beamed, shade));
    if (app.light.sky) {
        gpu_span_begin(GPU_SPAN_SKY);
        dome_draw(&app.dome, &dome, &app.camera, aspect);
        gpu_span_end(GPU_SPAN_SKY);
    }
    gpu_span_end(GPU_SPAN_TERRAIN);
    gpu_span_end(GPU_SPAN_LAND);
    BlockMark mark;
    if (aiming(view) && block_mark_of(&app.ui.look.crosshair, &app.dig.aim, &app.camera, aspect, &mark)) {
        block_mark_draw(&app.block_mark, &mark);
    }
    sg_end_pass();
}

static void report_gpu(MorkCore *core, const GpuTimes *gpu)
{
    static const MorkTiming TIMINGS[GPU_SPANS] = {
        [GPU_SPAN_FRAME] = MorkTiming_Gpu,
        [GPU_SPAN_UPLOAD] = MorkTiming_GpuUpload,
        [GPU_SPAN_ACTORS] = MorkTiming_GpuActors,
        [GPU_SPAN_TERRAIN] = MorkTiming_GpuTerrain,
        [GPU_SPAN_SKY] = MorkTiming_GpuSky,
        [GPU_SPAN_PLANTS] = MorkTiming_GpuPlants,
        [GPU_SPAN_LAND] = MorkTiming_GpuLand,
        [GPU_SPAN_WINDOW] = MorkTiming_GpuWindow,
    };
    for (int span = 0; span < GPU_SPANS; span++) {
        if (gpu->timed[span]) {
            report_timing(core, TIMINGS[span], gpu->ns[span]);
        }
    }
}

/* The world as viewpoint `viewpoint` shows it, saved as that viewpoint's shot. */
static bool save_viewpoint_shot(int32_t viewpoint)
{
    if (!terrain_culled_for(&app.terrain, &app.camera, world_aspect())) {
        fprintf(stderr, "the shot of viewpoint %s has its terrain culled for another camera\n",
                app.settings.view.viewpoints[viewpoint].name);
        return false;
    }
    char path[SHOT_PATH_CAPACITY];
    int written = snprintf(path, sizeof path, "%s/%s.png", app.options.viewpoint_shots_dir,
                           app.settings.view.viewpoints[viewpoint].name);
    if (written < 0 || (size_t)written >= sizeof path
        || !shot_save_image(path, world_target_shown(&app.target), app.target.width, app.target.height)) {
        fprintf(stderr, "the shot of viewpoint %s failed\n", app.settings.view.viewpoints[viewpoint].name);
        return false;
    }
    printf("shot: viewpoint %s, %" PRIu32 " runs of %d quads drawn, session %s\n",
           app.settings.view.viewpoints[viewpoint].name, terrain_cull_runs(&app.terrain.cull), MORK_RUN_QUADS,
           app.visit.stage == VISIT_LISTEN ? "held" : "ended");
    fflush(stdout);
    return true;
}

/* In a check run, keeps the camera at the viewpoint whose hold ended with this frame, `ended`, or -1,
   until the light check has judged a frame of it (check_frame). */
static void check_wait(int32_t ended)
{
    if (ended < 0 || !app.options.check_light) {
        return;
    }
    app.check.waiting = true;
    app.check.viewpoint = ended;
    app.check.frames = 0;
    app.check.judging_ns = 0;
    camera_path_keep(&app.path, true, now_ms());
}

/* Why a judged frame fails its viewpoint, or null when it passes: a pixel drawn darker than the
   sim, or one in front of a slant brighter than any light that reaches it, a slope drawn where no slant lies so, a
   face drawn with a cube right before it, a published limb-shade record wrong, or a frame that proves too little to
   pass, judging none of its pixels, more than CHECK_MOST_SKIPPED_PERCENT of them skipped, or any in a chunk the client
   does not hold. A settled frame draws none of those but trees and rocks: they are drawn for each column up to one past
   the view distance, where no chunk need be held, and in one the server refused as far from the player; the core judges
   them there by what it knows without the chunk. A darker
   pixel is named last: a run darkened on purpose is to fail for that alone (map_darkened, tools/harness), so whatever
   else is wrong is told first. With the light's trial, neither may any of its `low_shades` be under the floor. */
static const char *check_failure(const MorkLightCheck *judged, uint32_t low_shades)
{
    if (low_shades > 0) {
        return "a pixel shaded under the floor";
    }
    uint32_t samples = judged->judged + judged->skipped + judged->outside + judged->no_slant + judged->buried;
    if (judged->brighter > 0) {
        return "a pixel drawn brighter than any light that reaches it";
    }
    if (judged->no_slant > 0) {
        return "a slope drawn where no slant lies so";
    }
    if (judged->buried > 0) {
        return "a face drawn with a cube right before it";
    }
    if (judged->edges > 0) {
        return "an edge in the light of the ground";
    }
    if (judged->judged == 0) {
        return "no pixel judged";
    }
    if ((uint64_t)judged->skipped * 100 > (uint64_t)samples * CHECK_MOST_SKIPPED_PERCENT) {
        return "too many pixels skipped";
    }
    if (judged->outside > 0) {
        return "a pixel in a chunk not held";
    }
    if (judged->darker > 0 && judged->bad_records > 0) {
        return "a pixel drawn darker than the sim and a shade record wrong";
    }
    if (judged->bad_records > 0) {
        return "a shade record wrong";
    }
    return judged->darker > 0 ? "a pixel drawn darker than the sim" : nullptr;
}

/* Keeps what the check of viewpoint `name` read back in the folder MORK_CHECK_DUMP names, when it names one. */
static bool check_dump(const char *name, const MorkView *view)
{
    const char *folder = getenv("MORK_CHECK_DUMP");
    if (folder == nullptr) {
        return true;
    }
    char path[SHOT_PATH_CAPACITY];
    int written = snprintf(path, sizeof path, "%s/%s.light", folder, name);
    if (written < 0 || (size_t)written >= sizeof path) {
        fprintf(stderr, "the dump of viewpoint %s has too long a path\n", name);
        return false;
    }
    LightDumpHead head = {
        .width = (float)app.target.width,
        .height = (float)app.target.height,
        .ms_of_day = (float)view->sky.ms_of_day,
        .max_light = (float)app.settings.view.max_light,
        .exponent = app.settings.view.light_exponent,
    };
    memcpy(head.shares, app.settings.view.light_faces, sizeof head.shares);
    return light_check_dump(&app.check.readback, path, &head);
}

/* In a check run waiting at a viewpoint, once the world's pass has ended: has the core judge the
   frame just drawn of `view`, when the view says it is settled. Returns the viewpoint once a frame of
   it is judged, or once it has waited content's frames for one, whose shot is then due; -1 while it
   waits. A frame that fails (check_failure), a viewpoint no frame of which was judged, or a check that
   could not run fails the run. */
static int32_t check_frame(MorkCore *core, const MorkView *view)
{
    if (!app.check.waiting) {
        return -1;
    }
    uint64_t start = now_ns();
    MorkLightCheck judged = {};
    bool ran = true;
    if (view->settled) {
        MorkLightFrame frame = {
            .eye = app.camera.eye,
            .settle_epoch = view->settle_epoch,
            .clock_tick = view->clock_tick,
            .width = (uint32_t)app.target.width,
        };
        ran = light_check_judge(&app.check.readback, core, app.target.check, app.target.check_part, app.target.width,
                                app.target.height, &frame, &app.light, &judged);
    }
    app.check.judging_ns += now_ns() - start;
    app.check.frames++;
    if (ran && !judged.settled && app.check.frames < app.settings.view.check_settle_frames) {
        return -1;
    }
    int32_t viewpoint = app.check.viewpoint;
    const char *name = app.settings.view.viewpoints[viewpoint].name;
    app.check.waiting = false;
    camera_path_keep(&app.path, false, now_ms());
    /* The light's trial (never merged) keeps what it read of a frame the core would not judge too: a settled one with a
       pixel out of the core's reach somewhere still says which are a figure's. */
    bool kept = !(judged.settled || (!ran && view->settled)) || check_dump(name, view);
    ran = ran && kept;
    const char *failure = nullptr;
    if (!ran) {
        failure = "could not be judged";
        printf("check: viewpoint %s %s\n", name, failure);
    } else if (judged.unheld_carrier) {
        failure = "a carried light's box not all held";
        printf("check: viewpoint %s unjudged in %" PRIu32 " frames: %s\n", name, app.check.frames, failure);
    } else if (!judged.settled) {
        failure = "never settled";
        printf("check: viewpoint %s %s in %" PRIu32 " frames\n", name, failure, app.check.frames);
    } else {
        failure = check_failure(&judged, app.check.readback.low_shades);
        uint32_t samples = judged.judged + judged.skipped + judged.outside + judged.no_slant + judged.buried;
        printf("check: viewpoint %s, %" PRIu32 " samples, %" PRIu32 " judged, %" PRIu32 " lit, %" PRIu32
               " carried, %" PRIu32 " beamed, %" PRIu32 " actors, %" PRIu32 " coarse, %" PRIu32
               " coarse-beamed, %" PRIu32 " plants, %" PRIu32 " plants-beamed, %" PRIu32
               " plants-unheld, %" PRIu32 " plants-refused, %" PRIu32 " skipped, %" PRIu32 " skipped-by-edge, %" PRIu32 " skipped-edge-on, %" PRIu32
               " skipped-shut, %" PRIu32 " outside, %" PRIu32 " darker, %" PRIu32 " darker-terrain, %" PRIu32
               " darker-actors, %" PRIu32 " darker-plants, %" PRIu32 " darker-plants-beamed, %" PRIu32 " darker-trims, %" PRIu32
               " bad-records, %" PRIu32 " bounded, %" PRIu32 " brighter, %" PRIu32 " slopes, %" PRIu32 " slopes-carried, %" PRIu32 " trims, %" PRIu32 " strips, %" PRIu32 " strips-carried, %" PRIu32 " leans, %" PRIu32 " leans-carried, %" PRIu32 " no-slant, %" PRIu32
               " buried, %" PRIu32 " ground-pairs, %" PRIu32 " edges, worst %.3f levels at voxel (%" PRId32 ", %" PRId32 ", %" PRId32 "), most over %.3f at (%" PRId32 ", %" PRId32
               ", %" PRId32 "), first of no slant at (%" PRId32 ", %" PRId32 ", %" PRId32 "), first of buried at (%" PRId32 ", %" PRId32
               ", %" PRId32 "), most step %.3f at (%" PRId32 ", %" PRId32 ", %" PRId32
               "), %.1f ms over %" PRIu32
               " frames%s%s\n",
               name, samples, judged.judged, judged.lit, judged.carried, judged.beamed, judged.actors, judged.coarse,
               judged.coarse_beamed, judged.plants, judged.plants_beamed, judged.plants_unheld, judged.plants_refused,
               judged.skipped, judged.skipped_by_edge, judged.skipped_edge_on,
               judged.skipped_shut, judged.outside, judged.darker, judged.darker_terrain,
               judged.darker_actors, judged.darker_plants, judged.darker_plants_beamed, judged.darker_trims, judged.bad_records,
               judged.bounded, judged.brighter, judged.slopes, judged.slopes_carried, judged.trims, judged.strips, judged.strips_carried, judged.leans, judged.leans_carried, judged.no_slant, judged.buried,
               judged.ground_pairs, judged.edges,
               (double)judged.worst, judged.worst_voxel[0], judged.worst_voxel[1],
               judged.worst_voxel[2], (double)judged.most_over, judged.over_voxel[0], judged.over_voxel[1],
               judged.over_voxel[2], judged.no_slant_voxel[0], judged.no_slant_voxel[1], judged.no_slant_voxel[2],
               judged.buried_voxel[0], judged.buried_voxel[1], judged.buried_voxel[2],
               (double)judged.most_step, judged.step_voxel[0], judged.step_voxel[1],
               judged.step_voxel[2], (double)app.check.judging_ns / 1e6, app.check.frames, failure != nullptr ? ": fails, " : "",
               failure != nullptr ? failure : "");
    }
    if (app.light.shade && ran && judged.settled) {
        printf("shade: viewpoint %s, %" PRIu32 " pixels under the floor", name, app.check.readback.low_shades);
        if (!app.light.figures) {
            printf(", and %" PRIu32 " of figures, not held to it: content's shares shade them", app.check.readback.low_figures);
        }
        printf("\n");
    }
    app.shot_failed = app.shot_failed || failure != nullptr;
    fflush(stdout);
    return viewpoint;
}

/* Saves the UI's screen as the command line's click presses one of its buttons, named for the stage
   it shows: the frame the click lands on is one its window has stood still for. */
static bool save_ui_shot(void)
{
    char name[SHOT_PATH_CAPACITY];
    ui_window_shot_name(&app.ui, name, sizeof name);
    char path[SHOT_PATH_CAPACITY];
    int written = snprintf(path, sizeof path, "%s/%s.png", app.options.ui_shots_dir, name);
    if (written < 0 || (size_t)written >= sizeof path || !shot_save(path, sapp_width(), sapp_height())) {
        fprintf(stderr, "the shot of the UI at %s failed\n", name);
        return false;
    }
    printf("shot: ui %s\n", name);
    return true;
}

/* Whether the visit keeps its session for the shot from the eyes --eyes asks for, which it takes once the visit has
   heard its ticks: the own body is placed about the eye by the session's pump. */
static bool stays_for_eyes(void)
{
    return app.options.eyes_shot_path != nullptr && !app.eyes_shot && app.visit.ok;
}

/* How long after a scripted build the shot from the eyes is taken, in ms: the own strike starts as the build is
   asked for, and its arm is in view, looking down at the ground it builds on, for some 0.3 s of the base doll's
   jab (doll_melee/unarmed_strike_jab, as frames drawn from the eyes through it showed). A player
   that has asked for no build for EYES_SHOT_BUILDLESS_MS, as one whose aim finds nothing to build at, is shot as
   it is, and the shot says how long since its last build. */
constexpr uint64_t EYES_SHOT_AFTER_BUILD_MS = 150;
constexpr uint64_t EYES_SHOT_AFTER_BUILD_UNTIL_MS = 250;
constexpr uint64_t EYES_SHOT_BUILDLESS_MS = 2000;

/* Whether this frame is the one for the shot from the eyes: the visit has heard its ticks with the camera in them,
   and a player that builds is a strike's arm's way into its latest strike. */
static bool eyes_shot_due(void)
{
    if (!stays_for_eyes() || !app.visit.heard || !app.in_eyes || app.visit.stage != VISIT_LISTEN) {
        return false;
    }
    if (app.options.break_every == 0 && app.options.place_every == 0) {
        return true;
    }
    uint64_t now = now_ms();
    if (app.heard_ms == 0) {
        app.heard_ms = now;
    }
    uint64_t since = now - app.built_ms;
    bool striking = app.built_ms > 0 && since >= EYES_SHOT_AFTER_BUILD_MS && since < EYES_SHOT_AFTER_BUILD_UNTIL_MS;
    return striking || (now - app.heard_ms >= EYES_SHOT_BUILDLESS_MS && since >= EYES_SHOT_BUILDLESS_MS);
}

/* The world from the player's eyes, saved where --eyes says, while the session holds it. */
static bool save_eyes_shot(void)
{
    if (!terrain_culled_for(&app.terrain, &app.camera, world_aspect())
        || !shot_save_image(app.options.eyes_shot_path, world_target_shown(&app.target), app.target.width,
                            app.target.height)) {
        fprintf(stderr, "the shot from the eyes failed\n");
        return false;
    }
    printf("shot: eyes, %" PRIu32 " runs of %d quads drawn, %" PRIu64 " builds asked, the last %" PRIu64
           " ms before, session %s\n",
           terrain_cull_runs(&app.terrain.cull), MORK_RUN_QUADS, app.dig.asked, app.dig.asked > 0 ? now_ms() - app.built_ms : 0,
           app.visit.stage == VISIT_LISTEN ? "held" : "ended");
    fflush(stdout);
    return true;
}

/* Whether the client has shown all it was asked to: the visit, and every viewpoint when their
   shots are wanted and the visit came to them; or why it did not start, when it did not. */
static bool shown(void)
{
    if (app.host.core == nullptr) {
        return ui_window_settled(&app.ui);
    }
    bool viewpoints_flown = app.options.viewpoint_shots_dir == nullptr || !app.visit.ok
                         || (camera_path_done(&app.path) && !app.check.waiting);
    return visit_done(&app.visit) && viewpoints_flown && ui_window_settled(&app.ui);
}

/* The movement modes as the log names them. */
static const char *const MODE_NAMES[MORK_MOVEMENT_MODES] = {
    [MorkMovementMode_Walk] = "walk",
    [MorkMovementMode_Fly] = "fly",
    [MorkMovementMode_FlyThrough] = "fly_through",
    [MorkMovementMode_Climb] = "climb",
};

/* Asks the server to move the player in the mode of the devtool at `tool` in content's list, or
   to walk again when they already move in it. */
static void ask_tool(uint8_t tool, const MorkView *view)
{
    const MorkDevtool *asked = &app.settings.devtools.tools[tool];
    MorkMovementMode mode = view->player.mode == asked->mode ? MorkMovementMode_Walk : asked->mode;
    printf("devtools: %s asks for mode %s\n", asked->id, MODE_NAMES[mode]);
    fflush(stdout);
    walk_mode(&app.walk, mode);
}

/* Says when the server moves the player in another mode, as it grants one asked for. */
static void say_mode(const MorkView *view)
{
    if (view->player.mode != app.mode_said) {
        app.mode_said = view->player.mode;
        printf("movement: mode %s\n", MODE_NAMES[app.mode_said]);
        fflush(stdout);
    }
}

/* Makes the offer at `choice` of the view setting `setting` the player's choice. The pane shows the refusal of
   one that cannot be had, so only a fault is left to say. */
static void choose_view(uint8_t setting, uint8_t choice)
{
    static const char *const SETTING_NAMES[] = {
        [MorkViewSetting_Distance] = "distance",
        [MorkViewSetting_Coarse] = "coarse",
        [MorkViewSetting_Fog] = "fog",
    };
    MorkResult chosen = mork_core_choose_view(app.host.core, setting, choice);
    if (chosen != MorkResult_Ok) {
        fprintf(stderr, "view settings: %s offer %u not chosen (result %u)\n", SETTING_NAMES[setting], choice + 1U,
                (unsigned)chosen);
        return;
    }
    printf("view settings: chose %s offer %u\n", SETTING_NAMES[setting], choice + 1U);
    fflush(stdout);
}

/* What the player asked for through the UI; `view` is the player's while they are in the world, and
   nullptr otherwise, when a tool asks for nothing. */
static void act(UiAsk ask, const MorkView *view)
{
    switch (ask.intent) {
    case UI_INTENT_RETRY:
        if (visit_can_retry(&app.visit)) {
            visit_retry(&app.visit);
        }
        break;
    case UI_INTENT_QUIT:
        printf("ui: the player quit\n");
        sapp_request_quit();
        break;
    case UI_INTENT_TRUST:
        visit_trust(&app.visit, true);
        break;
    case UI_INTENT_LEAVE:
        visit_trust(&app.visit, false);
        break;
    case UI_INTENT_KNOWN_SERVER:
        ui_window_show_known_server(&app.ui, true);
        break;
    case UI_INTENT_FORGET:
        visit_forget(&app.visit);
        break;
    case UI_INTENT_BACK:
        ui_window_show_known_server(&app.ui, false);
        break;
    case UI_INTENT_TOOL:
        if (view != nullptr) {
            ask_tool(ask.tool, view);
        }
        break;
    case UI_INTENT_VIEW_SETTINGS:
        if (view != nullptr) {
            choose_view(ask.setting, ask.choice);
        }
        break;
    case UI_INTENT_NONE:
        break;
    }
}

/* What the debug text says of the profile just written, for a while: `what`, then the first line of
   `detail`, cut to the text's line with an ellipsis, as the log says it whole. */
static void say_profile(const char *what, const char *detail)
{
    char *line = app.debug.profile;
    int written = snprintf(line, sizeof app.debug.profile, "%s: %.*s", what, (int)strcspn(detail, "\n"), detail);
    if (written >= (int)sizeof app.debug.profile) {
        memcpy(line + sizeof app.debug.profile - sizeof "...", "...", sizeof "...");
    }
    app.debug.profile_until_ns = now_ns() + (uint64_t)app.settings.debug_text.profile_shown_ms * NANOS_PER_MILLI;
}

/* Writes a play profile for `cause` and says where on stdout, or why not on stderr, and in the debug
   text for a while; what older profiles could not be removed is said too. */
static void write_profile(MorkProfileCause cause)
{
    char gpu[GPU_DESCRIPTION_BYTES];
    gpu_describe(gpu, sizeof gpu);
    char path[PROFILE_PATH_CAPACITY];
    char why[PROFILE_WHY_BYTES];
    MorkResult result =
        mork_core_write_profile(app.host.core, (uint32_t)cause, gpu, GPU_TIMER_RING, path, sizeof path, why, sizeof why);
    if (result != MorkResult_Ok) {
        fprintf(stderr, "no profile was written (result %u): %s\n", (unsigned)result, why);
        say_profile("no profile was written", why);
        return;
    }
    printf("profile written: %s\n", path);
    say_profile("profile written", path);
    if (why[0] != '\0') {
        fprintf(stderr, "older profiles stay:\n%s", why);
    }
    fflush(stdout);
}

/* What the player held down is over as the UI takes the input, before the next frame's play, and so is a build not
   yet sent: it would else be made under the panel. */
static void cancel_presses(void)
{
    walk_cancel_presses(&app.walk);
    dig_cancel(&app.dig, &app.walk);
}

static void event(const sapp_event *event)
{
    if (event->type == SAPP_EVENTTYPE_UNFOCUSED) {
        /* No key-up comes for a key held through the loss, whatever the screen up: the walk lets go
           of the keyboard's keys, in every run, before the pointer's own part of it, and no build
           goes out for a player who has looked away. */
        walk_release_keys(&app.walk);
        dig_cancel(&app.dig, &app.walk);
    }
    /* The debug text's key and the profile key are theirs alone: neither the UI nor the walk sees
       them go down or up. A client whose core did not start has no frames to write. */
    bool key = event->type == SAPP_EVENTTYPE_KEY_DOWN || event->type == SAPP_EVENTTYPE_KEY_UP;
    bool pressed = event->type == SAPP_EVENTTYPE_KEY_DOWN && !event->key_repeat;
    if (key && (uint32_t)event->key_code == app.settings.debug_text_key) {
        if (pressed) {
            app.debug.level = debug_level_next(&app.settings.debug_text, app.debug.level);
            app.debug.due = true;
        }
        return;
    }
    if (key && (uint32_t)event->key_code == app.settings.profile_key) {
        if (pressed && app.host.core != nullptr) {
            app.profile_asked = true;
        }
        return;
    }
    /* The UI takes the devtools key, and input only while a screen with controls or the devtools
       panel is up; otherwise every event is the walk's. A key let go while the UI has the input
       still reaches the walk, so a key held when a screen came up does not stay held. */
    if (ui_window_event(&app.ui, event)) {
        /* A key the panel took the press of, which this release must not count as one the walk saw. */
        if (ui_window_holds_input(&app.ui)) {
            cancel_presses();
        }
        if (event->type == SAPP_EVENTTYPE_KEY_UP) {
            walk_event(event);
        } else if (event->type == SAPP_EVENTTYPE_MOUSE_UP && event->mouse_button == SAPP_MOUSEBUTTON_LEFT) {
            dig_break_press(&app.dig, false);
        }
        return;
    }
    if (pointer_event(event)) {
        return;
    }
    walk_event(event);
    hand_event(event);
    dig_event(event);
}

/* The shots the command line asked for that this frame shows: the viewpoint whose hold ended with it,
   or -1, the UI's screen as a click presses its button, and the last frame, once all is shown. */
static void take_shots(int32_t viewpoint_ended)
{
    if (viewpoint_ended >= 0 && app.options.viewpoint_shots_dir != nullptr && !save_viewpoint_shot(viewpoint_ended)) {
        app.shot_failed = true;
        sapp_request_quit();
    }
    if (app.ui.pressing && app.options.ui_shots_dir != nullptr && !save_ui_shot()) {
        app.shot_failed = true;
        sapp_request_quit();
    }
    if (eyes_shot_due()) {
        app.eyes_shot = true;
        if (!save_eyes_shot()) {
            app.shot_failed = true;
            sapp_request_quit();
        }
    }
    if (shown() && ++app.frames_after_done == FRAMES_AFTER_DONE && app.options.shot_path != nullptr) {
        if (!shot_save(app.options.shot_path, sapp_width(), sapp_height())) {
            app.shot_failed = true;
            fprintf(stderr, "the shot failed\n");
        }
        sapp_request_quit();
    }
}

/* A frame of the client whose core did not start: the UI's screen that says why, over the
   letterbox's colour, until the player quits: it is all they may ask for, as there is no visit. */
static void not_started_frame(void)
{
    UiAsk asked = ui_window_update(&app.ui, nullptr, nullptr, nullptr);
    if (asked.intent == UI_INTENT_QUIT) {
        act(asked, nullptr);
    }
    ui_window_flush(&app.ui);
    const float *letterbox = app.settings.view.letterbox_colour;
    sg_begin_pass(&(sg_pass){
        .action.colors[0] = { .load_action = SG_LOADACTION_CLEAR,
                              .clear_value = { letterbox[0], letterbox[1], letterbox[2], 1.0f } },
        .swapchain = sglue_swapchain(),
        .label = "window pass",
    });
    ui_window_draw(&app.ui);
    sg_end_pass();
    take_shots(-1);
    sg_commit();
}

static void report_builds(MorkCore *core)
{
    char text[MORK_BUILDS_REPORT_BYTES];
    if (mork_core_builds_report(core, text, sizeof text) != MorkResult_Ok) {
        fprintf(stderr, "the predicted builds report did not fit its text\n");
        return;
    }
    fputs(text, stdout);
    fflush(stdout);
}

/* What the player's walk came to, each line prefixed (e.g. "settling " at the settle clear). */
static void report_walk_prefixed(MorkCore *core, const char *prefix)
{
    char text[MORK_WALK_REPORT_BYTES];
    if (mork_core_walk_report(core, text, sizeof text) != MorkResult_Ok) {
        fprintf(stderr, "the walk's report did not fit its text\n");
        return;
    }
    const char *line = text;
    while (*line != '\0') {
        const char *end = strchr(line, '\n');
        size_t len = end != nullptr ? (size_t)(end - line) + 1 : strlen(line);
        printf("%s%.*s", prefix, (int)len, line);
        if (end == nullptr) {
            putchar('\n');
            break;
        }
        line = end + 1;
    }
    fflush(stdout);
}

/* Starts the frames' timings and the GPU's counts over at a frame's start, so that what follows holds no
   earlier frame: GPU results still pending are dropped, and the exit's figures count frames from here. */
static void count_from_here(MorkCore *core)
{
    if (mork_core_timings_clear(core) != MorkResult_Ok) {
        fprintf(stderr, "the core gave an error when asked to clear its timings\n");
    }
    gpu_timer_restart();
    memset(&app.exposure, 0, sizeof app.exposure);
    app.cracked = (TerrainCrackedSpread){};
    app.marked = (PlantsMarkedSpread){};
    plants_scene_clear_stats(&app.plants.scene);
    app.counted_from = app.frames;
}

/* Gives each session its own figures (begin_rejoin): the frame after the one that wrote the ending
   session's profile counts them anew. True on that frame, whose interval spans the profile's write and is
   skipped. */
static bool rejoin_frame_begin(MorkCore *core)
{
    if (!app.rejoin.count_anew) {
        return false;
    }
    app.rejoin.count_anew = false;
    count_from_here(core);
    return true;
}

/* Opens the settled window at the first frame start after visit.settled: prints the settling
   phase's walk and refetches, clears prediction counts and timings, and snaps the baseline
   counters. Returns true on the frame that opens the window so its frame-interval is skipped. */
static bool settle_frame_begin(MorkCore *core)
{
    if (!app.options.settle || !app.visit.settled || app.settle_cleared) {
        return false;
    }
    report_walk_prefixed(core, "settling ");
    const MorkView *view = mork_core_view(core);
    if (view != nullptr) {
        app.settle_refetches = view->world.refetches;
        app.settle_column_refetches = view->world.column_refetches;
        app.settle_digests_differing = view->world.digests_differing;
        printf("settling refetches: chunks %" PRIu64 ", columns %" PRIu64 ", digests differing %" PRIu64 "\n",
               app.settle_refetches, app.settle_column_refetches, app.settle_digests_differing);
        fflush(stdout);
    }
    if (mork_core_prediction_counts_clear(core) != MorkResult_Ok) {
        fprintf(stderr, "the core gave an error when asked to clear its prediction counts\n");
    }
    count_from_here(core);
    app.settle_cleared = true;
    return true;
}

/* The figures a measured window covers, as it closes: the actors drawn, the timings, and the GPU's
   untimed frames, all over the same frames. The run's end prints none again, as the frames after
   the window would blur them. The GPU timer still runs, so the window's last few frames, whose
   results are not in yet, count as neither timed nor untimed. The queue's pressure and the
   predicted builds are visit-wide (the whole run's so far, the join's with it). */
static void report_window(MorkCore *core, const MorkView *view)
{
    actors_scene_report(&app.actors);
    plants_scene_report(&app.plants.scene);
    report_timings(core);
    measure_report_pre_window(&app.measure, core);
    printf("untimed gpu frames: %" PRIu64 " of %" PRIu64 "\n", gpu_timer_dropped(), app.measure.frames);
    terrain_cracked_report(&app.cracked);
    plants_marked_report(&app.marked);
    beam_exposure_report(&app.exposure);
    report_queue(&view->workers);
    report_builds(core);
}

/* Both figures' shapes as one line saying why the window could not be read. */
static void figures_unknown(MorkResult result)
{
    FigureLines *shapes[] = { &app.debug.compact, &app.debug.table };
    for (size_t i = 0; i < sizeof shapes / sizeof shapes[0]; i++) {
        shapes[i]->count = 1;
        snprintf(shapes[i]->line[0], FIGURE_LINE_BYTES, "figures: unknown (result %u)", (unsigned)result);
    }
}

/* At the debug text's cadence, whatever it shows: hands the core the process's resident bytes for
   the frames' rows, and when the level shows figures, makes their lines anew from the recent window.
   Reading the resident bytes is a system call and summing the window a walk of it, too dear for
   every frame; between two, the lines made last are drawn. A reading the system refuses is left out. */
static void debug_text_step(MorkCore *core, uint64_t start)
{
    if (!figures_due(start, app.debug.made_ns, app.settings.debug_text.redraw_ms, app.debug.due)) {
        return;
    }
    app.debug.due = false;
    app.debug.made_ns = start;
    uint64_t resident = 0;
    if (resident_bytes(&resident) && mork_core_frame_resident(core, resident) != MorkResult_Ok) {
        fprintf(stderr, "the core would not keep the resident bytes\n");
    }
    MorkDebugLevel level = app.debug.level;
    if (!debug_level_shows_compact(level) && !debug_level_shows_table(level)) {
        return;
    }
    uint32_t window_ms = app.settings.profiling.window_ms;
    FigureWindow window = { .window_ms = window_ms };
    MorkResult result = mork_core_recent_frames(core, figures_timings, FIGURES, window_ms, window.timings);
    if (result == MorkResult_Ok) {
        result = mork_core_recent_heap(core, window_ms, &window.heap);
    }
    if (result != MorkResult_Ok) {
        figures_unknown(result);
        return;
    }
    figures_compact(&window, &app.debug.compact);
    figures_table(&window, &app.debug.table);
}

/* The process's resident bytes and the Rust heap's, where the walk crossed into a square, at each rejoin and at the
   end, so that growth over the run shows. What C, the driver and Luau take shows in the resident bytes alone. A
   figure the system or the core refuses is said to be unknown. */
static void say_squares_memory(MorkCore *core, const char *where)
{
    uint64_t resident = 0;
    MorkRecentHeap heap = {};
    bool resident_known = resident_bytes(&resident);
    bool heap_known = mork_core_recent_heap(core, app.settings.profiling.window_ms, &heap) == MorkResult_Ok;
    printf("square memory: %s: resident %" PRIu64 " bytes%s, the Rust heap %" PRId64 " bytes%s\n", where, resident,
           resident_known ? "" : " (unknown)", heap.live_bytes, heap_known ? "" : " (unknown)");
}

/* Watches the client's squares after a frame's pump, where the walk's lines are asked for. */
static void squares_step(MorkCore *core, const MorkView *view)
{
    if (app.stretches.over_ns == 0) {
        return;
    }
    const MorkPosition *player = view->player.tick != 0 ? &view->player.position : nullptr;
    if (squares_watch_frame(&app.squares, &view->world.squares, player)) {
        char where[64];
        snprintf(where, sizeof where, "in square [%" PRId32 ", %" PRId32 "]", app.squares.square[0],
                 app.squares.square[1]);
        say_squares_memory(core, where);
    }
}

/* What the player's walk came to over the visit, on the log's lines (`mork_core_walk_report`). */
static void report_walk(MorkCore *core)
{
    char text[MORK_WALK_REPORT_BYTES];
    if (mork_core_walk_report(core, text, sizeof text) != MorkResult_Ok) {
        fprintf(stderr, "the walk's report did not fit its text\n");
        return;
    }
    fputs(text, stdout);
    if (app.walk.firings_dropped != 0) {
        printf("walk: %u actions dropped for a full queue\n", (unsigned)app.walk.firings_dropped);
    }
    fflush(stdout);
}

/* Writes the player's choice of view to their folder, when it changed since it was last written. */
static void keep_view_settings(MorkCore *core)
{
    uint8_t wrote = 0;
    char why[PROFILE_WHY_BYTES] = "";
    uint64_t start = now_ns();
    MorkResult kept = mork_core_keep_view_settings(core, &wrote, why, sizeof why);
    if (kept != MorkResult_Ok) {
        fprintf(stderr, "view settings: not kept (result %u): %s\n", (unsigned)kept, why);
        ui_window_view_settings_trouble(&app.ui, UI_SETTINGS_UNWRITTEN, why);
    } else if (wrote != 0) {
        printf("view settings: kept in %.3f ms\n", (double)(now_ns() - start) / 1e6);
        fflush(stdout);
    }
}

/* The view settings pane closed: the choice is kept, and a choice the session is too short for is had by
   joining again, which the next frame begins, so that the profile written then holds whole frames. */
static void view_settings_closed(MorkCore *core, const MorkView *view)
{
    keep_view_settings(core);
    app.rejoin.due = view->choices.rejoin_owed != 0 && playing(view);
}

/* Begins a rejoin that is due: the figures of the session ending are written, as at a quit, and the visit
   leaves and joins again. */
static void begin_rejoin(MorkCore *core, const MorkView *view)
{
    app.rejoin.due = false;
    if (!playing(view)) {
        return;
    }
    app.rejoin.held = true;
    app.rejoin.mode = view->player.mode;
    say_position("rejoin: left at", &view->player.position);
    report_walk(core);
    write_profile(MorkProfileCause_Rejoin);
    app.rejoin.written_ns = now_ns();
    app.rejoin.count_anew = true;
    actors_scene_new_session(&app.actors);
    plants_render_reset(&app.plants);
    visit_rejoin(&app.visit);
    app.rejoin.watching = true;
    app.rejoin.frames = 0;
    app.rejoin.worst_ns = 0;
}

/* The interval of the frame before, while a rejoin's old session is given back: its frames are counted from the
   one that left, of it only what came after its figures and profile were written, through the one that gave the
   block back. */
static void watch_rejoin(uint64_t interval_ns)
{
    if (!app.rejoin.watching) {
        return;
    }
    app.rejoin.frames++;
    app.rejoin.worst_ns = interval_ns > app.rejoin.worst_ns ? interval_ns : app.rejoin.worst_ns;
    if (!app.visit.block_given_back) {
        return;
    }
    app.rejoin.watching = false;
    printf("rejoin: %" PRIu32 " frames to the block given back, the longest %.3f ms\n", app.rejoin.frames,
           (double)app.rejoin.worst_ns / 1e6);
}

/* Begins the next of the rejoins `--rejoins` asks for, once the session's view has settled, saying the memory of
   the session it leaves, so that growth over them shows. */
static void next_rejoin(MorkCore *core)
{
    if (app.rejoin.left > 0 && !app.rejoin.due && !app.rejoin.held && app.visit.stage == VISIT_LISTEN
        && app.visit.settled) {
        char where[48];
        snprintf(where, sizeof where, "settled, %" PRIu32 " rejoins left", app.rejoin.left);
        say_squares_memory(core, where);
        app.rejoin.left--;
        app.rejoin.due = true;
    }
}

/* Once a rejoined player is placed, the camera is their eyes again, and the mode they moved in is asked for:
   asked before, the walk would drop it, and the server places a character walking. */
static void finish_rejoin(const MorkView *view)
{
    if (!app.rejoin.held || app.visit.rejoining || !playing(view)) {
        return;
    }
    app.rejoin.held = false;
    say_position("rejoin: placed at", &view->player.position);
    if (app.rejoin.mode != MorkMovementMode_Walk) {
        walk_mode(&app.walk, app.rejoin.mode);
    }
}

static void frame(void)
{
    if (app.content_failed || app.actors_failed || app.world_failed || app.ui_failed) {
        return;
    }
    if (app.host.core == nullptr) {
        not_started_frame();
        return;
    }
    /* The scopes count the main thread's CPU, as the budget does: the driver makes a frame wait
       for the screen inside whichever call first needs the GPU, and that wait is no system's. */
    MorkCore *core = app.host.core;
    uint64_t start = now_ns();
    /* A window opens before the frame counts anything, so that it holds whole frames, and leaves
       out its first frame's interval, which runs from a frame outside it. */
    bool opened = measure_frame_begin(&app.measure, core, start);
    if (opened) {
        memset(&app.exposure, 0, sizeof app.exposure);
        app.cracked = (TerrainCrackedSpread){};
        app.marked = (PlantsMarkedSpread){};
        plants_scene_clear_stats(&app.plants.scene);
    }
    bool settled_opened = settle_frame_begin(core);
    bool rejoin_counts = rejoin_frame_begin(core);
    CpuScope whole = cpu_scope_begin();
    if (app.frames > 0) {
        uint64_t waited_from =
            app.rejoin.written_ns > app.frame_start_ns ? app.rejoin.written_ns : app.frame_start_ns;
        watch_rejoin(start - waited_from);
    }
    if (app.frames > 0 && !opened && !settled_opened && !rejoin_counts) {
        report_timing(core, MorkTiming_FrameInterval, start - app.frame_start_ns);
        stretches_frame(&app.stretches, &app.walk, start - app.frame_start_ns, start);
        if (app.stretches.over_ns != 0 && app.walk.shuttling) {
            squares_watch_interval(&app.squares, start - app.frame_start_ns);
            stretches_mark(&app.stretches, app.squares.making, app.squares.let_go);
        }
    }
    if (app.frames == 1) {
        /* The first frame is on the screen once the second begins: sokol presents after each. */
        report_launch_mark("launch-to-first-frame");
    }
    app.frames++;
    app.frame_start_ns = start;
    /* After the interval, so a frame's row holds its interval to the next, and from the interval's
       own reading, so the rows' starts and the intervals are one clock's. */
    if (mork_core_frame_begin(core, start) != MorkResult_Ok) {
        fprintf(stderr, "the core would not begin a frame\n");
        app.core_failed = true;
        sapp_request_quit();
        return;
    }
    debug_text_step(core, start);
    /* A profile asked for last frame is written as this one begins: it holds that frame whole, and
       its stall falls in this frame's row, the row after the capture, never in a captured one. */
    if (app.profile_asked) {
        app.profile_asked = false;
        write_profile(MorkProfileCause_Key);
    }
    if (app.rejoin.due) {
        const MorkView *before = mork_core_view(core);
        if (before != nullptr) {
            begin_rejoin(core, before);
        }
    }

    MorkResult pumped = mork_core_pump(core);
    const MorkView *view = mork_core_view(core);
    if (pumped != MorkResult_Ok || view == nullptr) {
        fprintf(stderr, "the core gave an error for a frame (result %u)\n", (unsigned)pumped);
        app.core_failed = true;
        sapp_request_quit();
        return;
    }
    CpuScope visit = cpu_scope_begin();
    app.visit.for_play = for_play();
    app.visit.from_eyes = sees_from_eyes();
    app.visit.stays = for_play() || measure_holds(&app.measure) || stays_for_path() || stays_for_eyes()
                   || ui_window_steps_left(&app.ui) || app.rejoin.left > 0 || app.rejoin.due;
    visit_step(&app.visit);
    cpu_scope_end(core, MorkTiming_Visit, visit);
    squares_step(core, view);
    if (!play_step(core, view)) {
        app.core_failed = true;
        sapp_request_quit();
        return;
    }
    finish_rejoin(view);
    next_rejoin(core);
    say_mode(view);
    const MorkView *in_world = playing(view) ? view : nullptr;
    act(ui_window_update(&app.ui, core, &app.visit, in_world), in_world);
    if (ui_window_take_stand(&app.ui)) {
        walk_script(&app.walk, 0);
        walk_release_keys(&app.walk);
        if (playing(view)) {
            say_position("player: stood at", &view->player.position);
        }
    }
    if (ui_window_take_view_closed(&app.ui)) {
        view_settings_closed(core, view);
    }
    /* The panel or a screen can take the input here with no event of the window's, as a scripted key opens
       it: a press under it must not run on into a hold. */
    if (ui_window_holds_input(&app.ui)) {
        cancel_presses();
    }
    free_pointer_for_ui();
    watch_pointer();

    GpuTimes gpu = {};
    bool timed = gpu_timer_begin(&gpu);
    if (timed) {
        report_gpu(core, &gpu);
        beam_exposure_time(&app.exposure, &gpu);
    }
    app.drawn_beams = (BeamCounts){};
    int32_t viewpoint_ended = -1;
    if (!place_camera(view, &viewpoint_ended)) {
        fprintf(stderr, "the core gave an error for the camera's position\n");
        app.core_failed = true;
        sapp_request_quit();
    }
    check_wait(viewpoint_ended);
    visit_look_from(&app.visit, app.camera.eye.chunk);
    if (!update_actors(view)) {
        app.actors_failed = true;
        sapp_request_quit();
    }
    /* A pass that only clears takes the wait for the screen, ahead of the frame's work (gpu.h). Its
       colour is what the window shows around the world, and in place of it where there is none. */
    const float *letterbox = app.settings.view.letterbox_colour;
    sg_begin_pass(&(sg_pass){
        .action.colors[0] = { .load_action = SG_LOADACTION_CLEAR,
                              .clear_value = { letterbox[0], letterbox[1], letterbox[2], 1.0f } },
        .swapchain = sglue_swapchain(),
        .label = "wait pass",
    });
    sg_end_pass();
    gpu_span_begin(GPU_SPAN_FRAME);
    if (!upload_world(core)) {
        app.core_failed = true;
        sapp_request_quit();
    }
    CpuScope draw = cpu_scope_begin();
    float aspect = world_aspect();
    BeamUniforms beams = beams_seen(&app.beams, &app.camera, aspect);
    app.drawn_beams = (BeamCounts){ (uint32_t)__builtin_popcountll(app.beams.live), (uint32_t)beams.count[0] };
    draw_world(view, &beams);
    draw_text(view, start);
    if (aiming(view)) {
        draw_crosshair();
    }
    gpu_span_begin(GPU_SPAN_WINDOW);
    ui_window_flush(&app.ui);
    sg_begin_pass(&(sg_pass){
        .action.colors[0].load_action = SG_LOADACTION_LOAD,
        .swapchain = sglue_swapchain(),
        .label = "window pass",
    });
    world_target_blit(&app.target, sapp_width(), sapp_height());
    ui_window_draw(&app.ui);
    sg_end_pass();
    gpu_span_end(GPU_SPAN_WINDOW);
    cpu_scope_end(core, MorkTiming_Draw, draw);
    gpu_span_end(GPU_SPAN_FRAME);
    gpu_timer_end();
    beam_exposure_draw(&app.exposure, gpu_timer_frame(), app.drawn_beams);

    /* A check run shoots a viewpoint once its light check has judged a frame of it. The readback, which
       waits for the GPU, falls in the frame's timing: a check run is no measurement. */
    int32_t shot = app.options.check_light ? check_frame(core, view) : viewpoint_ended;
    take_shots(shot);
    sg_commit();
    cpu_scope_end(core, MorkTiming_Frame, whole);
    if (measure_frame_end(&app.measure, at_last_viewpoint(), view, terrain_cull_runs(&app.terrain.cull))) {
        report_window(core, view);
    }
}

static void cleanup(void)
{
    bool not_started = app.host.core == nullptr;
    bool failed = not_started || !visit_done(&app.visit) || !app.visit.ok || app.shot_failed
               || app.core_failed || app.content_failed || app.actors_failed || app.world_failed || app.ui_failed;
    /* Shut down first, so that the frames whose results were never read count as untimed. A window
       that closed printed the figures it covers (report_window); any other run prints the whole run's. */
    gpu_timer_shutdown();
    stretches_end(&app.stretches);
    if (app.stretches.over_ns != 0 && app.host.core != nullptr) {
        squares_watch_end(&app.squares);
        say_squares_memory(app.host.core, "at the end");
    }
    if (app.host.core != nullptr && app.measure.stage != MEASURE_CLOSED) {
        plants_scene_report(&app.plants.scene);
        report_timings(app.host.core);
        uint64_t timed_frames = app.frames >= app.counted_from ? app.frames - app.counted_from : 0;
        printf("untimed gpu frames: %" PRIu64 " of %" PRIu64 "\n", gpu_timer_dropped(), timed_frames);
        terrain_cracked_report(&app.cracked);
        plants_marked_report(&app.marked);
        beam_exposure_report(&app.exposure);
        const MorkView *view = mork_core_view(app.host.core);
        if (view != nullptr) {
            /* The worker queue's pressure still covers the whole visit (core/src/workers.rs). */
            report_queue(&view->workers);
        }
        report_walk(app.host.core);
        report_builds(app.host.core);
        if (view != nullptr) {
            uint64_t chunks = view->world.refetches >= app.settle_refetches
                            ? view->world.refetches - app.settle_refetches
                            : 0;
            uint64_t columns = view->world.column_refetches >= app.settle_column_refetches
                             ? view->world.column_refetches - app.settle_column_refetches
                             : 0;
            uint64_t differing = view->world.digests_differing >= app.settle_digests_differing
                               ? view->world.digests_differing - app.settle_digests_differing
                               : 0;
            printf("refetches: chunks %" PRIu64 ", columns %" PRIu64 ", digests differing %" PRIu64 "\n", chunks,
                   columns, differing);
            fflush(stdout);
        }
    }
    if (app.host.core != nullptr) {
        printf("builds: %" PRIu64 " asked of the server\n", app.dig.asked);
        report_memory();
    }
    /* A play run that failed writes one too: the frames up to the failure are the ones to send. A run that
       rejoined writes one in any case, for the session it ended in. */
    if (app.host.core != nullptr && (for_play() || app.visit.rejoined)) {
        write_profile(MorkProfileCause_Quit);
    }
    /* A client that quits with the pane open keeps what was chosen in it. */
    if (app.host.core != nullptr) {
        keep_view_settings(app.host.core);
    }
    /* Only once the core is down are the blocks it held the client's again. */
    if (host_close(&app.host)) {
        visit_release(&app.visit);
        actors_scene_release(&app.actors);
    }
    ui_window_close(&app.ui);
    plants_render_shutdown(&app.plants);
    terrain_shutdown(&app.terrain);
    light_check_shutdown(&app.check.readback);
    sg_shutdown();
    /* The exit status (above) tells scripts whether the visit held, even though sokol owns main. A
       client whose content did not load did not start either. */
    if (not_started || app.content_failed || (app.options.shot_path != nullptr && failed) || app.shot_failed) {
        exit(1);
    }
}

#ifdef _WIN32
/* Ends the process here when this machine's OpenGL cannot draw the world, before sokol_app makes the
   window: it stops the process where the driver gives no context of the version it asks for. The log
   says what is lacking, and a player is told in content's words; a scripted run only exits. */
static void require_world_gl(const sapp_desc *wanted)
{
    char adapter[GPU_DESCRIPTION_BYTES] = "unknown";
    GlCaps caps = gl_probe(wanted, adapter, sizeof adapter);
    char why[GL_LACK_BYTES];
    if (!gl_lacks(&caps, why, sizeof why)) {
        return;
    }
    const char *told = app.settings.start_failure_texts[MorkStartFailure_GpuUnfit].chars;
    printf("gpu %s\n", adapter);
    fflush(stdout);
    fprintf(stderr, "gpu: the world cannot be drawn: this machine's OpenGL lacks %s\n%s\n", why, told);
    fflush(stderr);
    if (for_play()) {
        windows_alert("mork", told);
    }
    exit(1);
}
#endif

sapp_desc sokol_main(int argc, char *argv[])
{
    /* What the process took before the client's own code ran: its loading and linking. */
    report_launch_mark("launch-to-main");
    if (!core_agrees()) {
        exit(1);
    }
    if (!utf8_arguments(&argc, &argv)) {
        fprintf(stderr, "the arguments are not text\n");
        exit(2);
    }
    if (!options_parse(&app.options, argc, argv, DEFAULT_CRASH_LOG)) {
        exit(2);
    }
    /* The window's player walks and pitches by its keys, so a walk given on the command line would be lost,
       but for a run seen from the eyes, which a script walks, and for a player that stands still in a scenario's
       run seen from elsewhere: it looks up or down as --pitch says, and in a run that flies viewpoints takes
       the kit's slot in its hand for the others to see. */
    bool stands = app.options.held_keys == 0 && app.options.pace == 1.0f && !options_for_play(&app.options);
    bool flies_viewpoints = app.options.viewpoint_shots_dir != nullptr;
    bool posed = stands && (flies_viewpoints || !app.options.hand_given);
    if (app.options.walks && app.options.eyes_shot_path == nullptr && !posed) {
        fprintf(stderr, "--hold and --pace are the headless client's, or need --eyes; --pitch too, but for a run "
                        "given --shot or --ticks, and --hand, but for one that flies viewpoints\n");
        exit(2);
    }
    if (!daylight_parse(&app.light, getenv("MORK_LIGHT"))) {
        exit(2);
    }
    crash_log_install(app.options.crash_log);
    /* The window opens before init runs, so its size is read from the content here. */
    if (!settings_load(&app.options, &app.settings)) {
        exit(1);
    }
    /* A measured window ends the visit, so a visit's length or settle gate cannot compete with it. */
    if (app.settings.view.measured && app.options.ticks_given) {
        fprintf(stderr, "--ticks cannot be given with a measured viewpoint, whose window ends the visit\n");
        exit(2);
    }
    if (app.settings.view.measured && app.options.settle) {
        fprintf(stderr, "--settle cannot be given with a measured viewpoint, whose window clears its own counts\n");
        exit(2);
    }
    sapp_desc window = {
        .init_cb = init,
        .frame_cb = frame,
        .event_cb = event,
        .cleanup_cb = cleanup,
        .width = (int)app.settings.window_width,
        .height = (int)app.settings.window_height,
        /* The harness closes the window by this title (tools/harness/src/window.rs). */
        .window_title = "mork",
        .logger.func = slog_func,
    };
#ifdef _WIN32
    require_world_gl(&window);
#endif
    app.debug.level = for_play() ? app.settings.debug_text.play_start : app.settings.debug_text.scripted_start;
    /* From here to launch-to-init is sokol's: the window and the graphics context, whose making waits
       for a suspended GPU to wake (L-QJRSJPSAI3AV32QW). Last in sokol_main, as the first-frame budget
       leaves that span out. */
    report_launch_mark("launch-to-main-end");
    return window;
}
