#include "launch.h"

#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "admission.h"
#include "platform.h"
#include "report.h"
#include "visit_log.h"
#include "walk.h"

/* Where content is looked for unless --content says otherwise: the folder the server defaults to too. */
#define DEFAULT_CONTENT_DIR "content"
/* Where `mork-assets unpack` is asked to put the asset packs beside a bundled client. */
#define DEFAULT_ASSETS_DIR "assets"

static bool parse_number(const char *text, uint64_t *out)
{
    char *end = nullptr;
    errno = 0;
    unsigned long long value = strtoull(text, &end, 10);
    if (errno != 0 || end == text || *end != '\0') {
        return false;
    }
    *out = value;
    return true;
}

/* The value after the flag at argv[*i], advancing past it; nullptr, after saying so, when it is missing. */
static const char *flag_value(int argc, char **argv, int *i)
{
    if (*i + 1 >= argc) {
        fprintf(stderr, "%s needs a value\n", argv[*i]);
        return nullptr;
    }
    *i += 1;
    return argv[*i];
}

static bool number_flag(int argc, char **argv, int *i, uint64_t *out)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    if (!parse_number(text, out)) {
        fprintf(stderr, "%s needs a number, not '%s'\n", flag, text);
        return false;
    }
    return true;
}

static bool u32_flag(int argc, char **argv, int *i, uint32_t *out)
{
    const char *flag = argv[*i];
    uint64_t number = 0;
    if (!number_flag(argc, argv, i, &number)) {
        return false;
    }
    if (number > UINT32_MAX) {
        fprintf(stderr, "%s needs a number that fits 32 bits\n", flag);
        return false;
    }
    *out = (uint32_t)number;
    return true;
}

static bool pitch_flag(int argc, char **argv, int *i, float *out)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    char *end = nullptr;
    errno = 0;
    /* Narrowed before it is held to the bound, a float, so that the bound itself is a pitch it takes. */
    float turns = (float)strtod(text, &end);
    if (errno != 0 || end == text || *end != '\0' || !(turns >= -WALK_PITCH_LIMIT_TURNS && turns <= WALK_PITCH_LIMIT_TURNS)) {
        fprintf(stderr, "%s needs turns from %g to %g, not '%s'\n", flag, -(double)WALK_PITCH_LIMIT_TURNS,
                (double)WALK_PITCH_LIMIT_TURNS, text);
        return false;
    }
    *out = turns;
    return true;
}

/* The `count` numbers of one entry, commas between, each within 32 bits: what follows them, or nullptr. */
static const char *entry_numbers(const char *at, long long *numbers, int count)
{
    for (int number = 0; number < count; number++) {
        if (number > 0 && *at++ != ',') {
            return nullptr;
        }
        char *end = nullptr;
        errno = 0;
        numbers[number] = strtoll(at, &end, 10);
        if (errno != 0 || end == at || numbers[number] < INT32_MIN || numbers[number] > INT32_MAX) {
            return nullptr;
        }
        at = end;
    }
    return at;
}

/* Cracks as --cracks takes them, `X,Y,Z,STAGE` each, a block and the stage it shows, from 1 to
   MORK_CRACK_STAGES, semicolons between: at most as many as a player is shown. */
static bool cracks_flag(int argc, char **argv, int *i, Options *options)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    options->crack_count = 0;
    for (const char *at = text;; at++) {
        long long numbers[4] = {};
        at = options->crack_count == MORK_CRACKS_SHOWN ? nullptr : entry_numbers(at, numbers, 4);
        if (at == nullptr || numbers[3] < 1 || numbers[3] > MORK_CRACK_STAGES) {
            break;
        }
        options->cracks[options->crack_count++] = (MorkCrack){
            .voxel = { (int32_t)numbers[0], (int32_t)numbers[1], (int32_t)numbers[2] },
            .stage = (uint8_t)numbers[3],
        };
        if (*at == '\0') {
            return true;
        }
        if (*at != ';') {
            break;
        }
    }
    fprintf(stderr, "%s needs at most %d cracks X,Y,Z,STAGE of stages 1 to %d, semicolons between, not '%s'\n", flag,
            MORK_CRACKS_SHOWN, MORK_CRACK_STAGES, text);
    return false;
}

/* Struck plants as --struck takes them, `CX,CZ,CELL,STAGE,SIDE` each: a plant by its chunk column and its cell in
   that, the stage of its damage, from 1 to MORK_CRACK_STAGES, and the side it shows it on, semicolons between: at
   most as many as a player is shown. */
static bool struck_flag(int argc, char **argv, int *i, Options *options)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    options->struck_count = 0;
    for (const char *at = text;; at++) {
        long long numbers[5] = {};
        at = options->struck_count == MORK_CRACKS_SHOWN ? nullptr : entry_numbers(at, numbers, 5);
        if (at == nullptr || numbers[2] < 0 || numbers[2] >= MORK_COLUMN_PLANTS || numbers[3] < 1
            || numbers[3] > MORK_CRACK_STAGES || numbers[4] < 0 || numbers[4] >= MORK_PLANT_SIDES) {
            break;
        }
        options->struck[options->struck_count++] = (MorkStruckPlant){
            .cx = (int32_t)numbers[0],
            .cz = (int32_t)numbers[1],
            .cell = (uint8_t)numbers[2],
            .stage = (uint8_t)numbers[3],
            .side = (uint8_t)numbers[4],
        };
        if (*at == '\0') {
            return true;
        }
        if (*at != ';') {
            break;
        }
    }
    fprintf(stderr,
            "%s needs at most %d plants CX,CZ,CELL,STAGE,SIDE of cells 0 to %d, stages 1 to %d and sides 0 to %d, "
            "semicolons between, not '%s'\n",
            flag, MORK_CRACKS_SHOWN, MORK_COLUMN_PLANTS - 1, MORK_CRACK_STAGES, MORK_PLANT_SIDES - 1, text);
    return false;
}

/* The plant to show as aimed at, as --aimed-plant takes it, `CX,CZ,CELL`. */
static bool aimed_plant_flag(int argc, char **argv, int *i, Options *options)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    long long numbers[3] = {};
    const char *rest = entry_numbers(text, numbers, 3);
    if (rest == nullptr || *rest != '\0' || numbers[2] < 0 || numbers[2] >= MORK_COLUMN_PLANTS) {
        fprintf(stderr, "%s needs a plant CX,CZ,CELL of cells 0 to %d, not '%s'\n", flag, MORK_COLUMN_PLANTS - 1, text);
        return false;
    }
    options->has_aimed_plant = true;
    options->aimed_plant = (PlantPlace){
        .cx = (int32_t)numbers[0], .cz = (int32_t)numbers[1], .cell = (uint8_t)numbers[2],
    };
    return true;
}

/* A share of the way, above 0 and at most 1, as --pace takes it. */
static bool pace_flag(int argc, char **argv, int *i, float *out)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    char *end = nullptr;
    errno = 0;
    float share = (float)strtod(text, &end);
    if (errno != 0 || end == text || *end != '\0' || !(share > 0.0f && share <= 1.0f)) {
        fprintf(stderr, "%s needs a share above 0 and at most 1, not '%s'\n", flag, text);
        return false;
    }
    *out = share;
    return true;
}

/* A kit slot, as --hand takes it: one any kit may have. The world joined may have a smaller kit, which
   walk_step drops the choice for. */
static bool hand_flag(int argc, char **argv, int *i, uint8_t *out)
{
    const char *flag = argv[*i];
    uint32_t slot = 0;
    if (!u32_flag(argc, argv, i, &slot)) {
        return false;
    }
    if (slot >= MORK_MAX_KIT_SLOTS) {
        fprintf(stderr, "%s needs a kit slot below %d, not %u\n", flag, MORK_MAX_KIT_SLOTS, (unsigned)slot);
        return false;
    }
    *out = (uint8_t)slot;
    return true;
}

/* Walk keys by name, comma separated, as --hold takes them, a bit for each. */
static bool keys_flag(int argc, char **argv, int *i, uint32_t *out)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    uint32_t keys = 0;
    for (const char *name = text;;) {
        size_t length = strcspn(name, ",");
        WalkKey key;
        if (!walk_key_named(name, length, &key)) {
            fprintf(stderr, "%s needs keys from forward, back, left, right, turn-left, turn-right, pitch-up, "
                            "pitch-down and jump, comma separated, not '%s'\n",
                    flag, text);
            return false;
        }
        keys |= 1u << key;
        if (name[length] == '\0') {
            break;
        }
        name += length + 1;
    }
    *out = keys;
    return true;
}

/* The part of the world --check-darken names. */
static bool darken_flag(int argc, char **argv, int *i, CheckDarken *out)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == nullptr) {
        return false;
    }
    if (strcmp(text, "terrain") == 0) {
        *out = CHECK_DARKEN_TERRAIN;
    } else if (strcmp(text, "actors") == 0) {
        *out = CHECK_DARKEN_ACTORS;
    } else if (strcmp(text, "plants") == 0) {
        *out = CHECK_DARKEN_PLANTS;
    } else if (strcmp(text, "plants-beam") == 0) {
        *out = CHECK_DARKEN_PLANTS_BEAM;
    } else if (strcmp(text, "plants-lamp") == 0) {
        *out = CHECK_DARKEN_PLANTS_LAMP;
    } else {
        fprintf(stderr, "%s needs terrain, actors, plants, plants-beam or plants-lamp, not '%s'\n", flag, text);
        return false;
    }
    return true;
}

bool options_parse(Options *options, int argc, char **argv, const char *default_crash_log)
{
    memset(options, 0, sizeof *options);
    options->pace = 1.0f;
    options->crash_log = default_crash_log;
    options->content_dir = DEFAULT_CONTENT_DIR;
    options->assets_dir = DEFAULT_ASSETS_DIR;
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--content") == 0) {
            if ((options->content_dir = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--player") == 0) {
            if ((options->player_dir = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--cache") == 0) {
            if ((options->cache_dir = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--trust-key") == 0) {
            if ((options->trust_key = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--assets") == 0) {
            if ((options->assets_dir = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
            options->assets_given = true;
        } else if (strcmp(argv[i], "--actors") == 0) {
            if (!u32_flag(argc, argv, &i, &options->actors)) {
                return false;
            }
            options->actors_given = true;
        } else if (strcmp(argv[i], "--crash-log") == 0) {
            if ((options->crash_log = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--shot") == 0) {
            if ((options->shot_path = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--viewpoint-shots") == 0) {
            if ((options->viewpoint_shots_dir = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--capture") == 0) {
            if ((options->capture_dir = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--capture-still") == 0) {
            options->capture_still = true;
        } else if (strcmp(argv[i], "--ui-clicks") == 0) {
            if ((options->ui_clicks = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--ui-shots") == 0) {
            if ((options->ui_shots_dir = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--ui-hold") == 0) {
            if (!u32_flag(argc, argv, &i, &options->ui_hold_frames)) {
                return false;
            }
        } else if (strcmp(argv[i], "--break-every") == 0) {
            if (!u32_flag(argc, argv, &i, &options->break_every)) {
                return false;
            }
        } else if (strcmp(argv[i], "--place-every") == 0) {
            if (!u32_flag(argc, argv, &i, &options->place_every)) {
                return false;
            }
        } else if (strcmp(argv[i], "--ticks") == 0) {
            if (!number_flag(argc, argv, &i, &options->ticks)) {
                return false;
            }
            options->ticks_given = true;
        } else if (strcmp(argv[i], "--latency-ms") == 0) {
            if (!u32_flag(argc, argv, &i, &options->latency_ms)) {
                return false;
            }
        } else if (strcmp(argv[i], "--loss-permille") == 0) {
            if (!u32_flag(argc, argv, &i, &options->loss_permille)) {
                return false;
            }
        } else if (strcmp(argv[i], "--seed") == 0) {
            if (!number_flag(argc, argv, &i, &options->seed)) {
                return false;
            }
        } else if (strcmp(argv[i], "--eyes") == 0) {
            if ((options->eyes_shot_path = flag_value(argc, argv, &i)) == nullptr) {
                return false;
            }
        } else if (strcmp(argv[i], "--crash-test") == 0) {
            options->crash_test = true;
        } else if (strcmp(argv[i], "--refuse-store") == 0) {
            options->refuse_store = true;
        } else if (strcmp(argv[i], "--pitch") == 0) {
            if (!pitch_flag(argc, argv, &i, &options->pitch_turns)) {
                return false;
            }
            options->walks = true;
            options->pitch_given = true;
        } else if (strcmp(argv[i], "--hold") == 0) {
            if (!keys_flag(argc, argv, &i, &options->held_keys)) {
                return false;
            }
            options->walks = true;
        } else if (strcmp(argv[i], "--shuttle") == 0) {
            if (!u32_flag(argc, argv, &i, &options->shuttle_m)) {
                return false;
            }
        } else if (strcmp(argv[i], "--stretch-over-us") == 0) {
            if (!u32_flag(argc, argv, &i, &options->stretch_over_us)) {
                return false;
            }
        } else if (strcmp(argv[i], "--rejoins") == 0) {
            if (!u32_flag(argc, argv, &i, &options->rejoins)) {
                return false;
            }
        } else if (strcmp(argv[i], "--pace") == 0) {
            if (!pace_flag(argc, argv, &i, &options->pace)) {
                return false;
            }
            options->walks = true;
        } else if (strcmp(argv[i], "--hand") == 0) {
            if (!hand_flag(argc, argv, &i, &options->hand)) {
                return false;
            }
            options->hand_given = true;
            options->walks = true;
        } else if (strcmp(argv[i], "--check-light") == 0) {
            options->check_light = true;
        } else if (strcmp(argv[i], "--check-darken") == 0) {
            if (!darken_flag(argc, argv, &i, &options->check_darken)) {
                return false;
            }
        } else if (strcmp(argv[i], "--cracks") == 0) {
            if (!cracks_flag(argc, argv, &i, options)) {
                return false;
            }
        } else if (strcmp(argv[i], "--struck") == 0) {
            if (!struck_flag(argc, argv, &i, options)) {
                return false;
            }
        } else if (strcmp(argv[i], "--aimed-plant") == 0) {
            if (!aimed_plant_flag(argc, argv, &i, options)) {
                return false;
            }
        } else if (strcmp(argv[i], "--settle") == 0) {
            options->settle = true;
        } else if (strcmp(argv[i], "--shade-async") == 0) {
            options->shade_async = true;
        } else if (options->address == nullptr && argv[i][0] != '-') {
            options->address = argv[i];
        } else {
            fprintf(stderr, "unknown argument '%s'\n", argv[i]);
            return false;
        }
    }
    if (options->address == nullptr) {
        fprintf(stderr, "usage: %s [--content DIR] [--player DIR] [--cache DIR] [--trust-key KEY] [--assets DIR] [--crash-log PATH] [--ticks N] [--latency-ms N] "
                        "[--shuttle METRES] [--stretch-over-us US] [--rejoins N (windowed)] "
                        "[--loss-permille N] [--seed N] [--shot PATH] [--viewpoint-shots DIR] [--capture DIR (windowed)] [--capture-still] [--ui-clicks VERB|key:KEY|stand[@FRAMES],...] [--ui-shots DIR] [--ui-hold FRAMES] "
                        "[--break-every TICKS] [--place-every TICKS] [--crash-test (headless)] [--refuse-store (windowed)] "
                        "[--pitch TURNS] [--hold KEY,...] [--pace SHARE] [--hand SLOT] [--eyes PATH (windowed)] "
                        "[--check-light (windowed)] [--check-darken terrain|actors|plants|plants-beam|plants-lamp] [--settle] [--shade-async (windowed)] [--actors N] [--cracks X,Y,Z,STAGE;... (windowed)] [--struck CX,CZ,CELL,STAGE,SIDE;... (windowed)] [--aimed-plant CX,CZ,CELL (windowed)] ADDRESS\n",
                argv[0]);
        return false;
    }
    if (options->viewpoint_shots_dir != nullptr && options_for_play(options)) {
        fprintf(stderr, "--viewpoint-shots needs --shot or --ticks: a run for play sees from the player's eyes and "
                        "flies no viewpoints\n");
        return false;
    }
    if (options->eyes_shot_path != nullptr && (options_for_play(options) || options->viewpoint_shots_dir != nullptr)) {
        fprintf(stderr, "--eyes needs --shot or --ticks and no --viewpoint-shots: it sees a scripted run from the "
                        "player's eyes, as a run for play always does, and flies no viewpoints\n");
        return false;
    }
    if (options->capture_dir != nullptr
        && (options->viewpoint_shots_dir != nullptr || options->eyes_shot_path != nullptr
            || options->crack_count != 0)) {
        fprintf(stderr, "--capture cannot be given with --viewpoint-shots, --eyes or --cracks: it places the "
                        "camera itself, and captures no cracks\n");
        return false;
    }
    if (options->capture_still && options->capture_dir == nullptr) {
        fprintf(stderr, "--capture-still needs --capture\n");
        return false;
    }
    if (options->shuttle_m != 0 && (options->held_keys & (1u << WALK_FORWARD)) == 0) {
        fprintf(stderr, "--shuttle needs --hold forward: it turns the keys of a player that walks on\n");
        return false;
    }
    if (options->stretch_over_us != 0 && options->shuttle_m == 0) {
        fprintf(stderr, "--stretch-over-us needs --shuttle: its lines are by the stretches of that walk\n");
        return false;
    }
    if (options->rejoins != 0 && (!options->settle || options->eyes_shot_path == nullptr)) {
        fprintf(stderr, "--rejoins needs --settle and --eyes: it leaves from where a settled player stands\n");
        return false;
    }
    if (options->check_light && options->viewpoint_shots_dir == nullptr) {
        fprintf(stderr, "--check-light needs --viewpoint-shots: it judges each viewpoint's shot\n");
        return false;
    }
    if (options->check_darken != CHECK_DARKEN_NONE && !options->check_light) {
        fprintf(stderr, "--check-darken needs --check-light: it darkens a check run's light to see the check fail\n");
        return false;
    }
    if (options->settle && options_for_play(options)) {
        fprintf(stderr, "--settle needs --shot or --ticks: a run for play has no scripted visit to settle\n");
        return false;
    }
    if (options->shade_async && options->check_light) {
        fprintf(stderr, "--shade-async cannot be given with --check-light: a light check shades in step\n");
        return false;
    }
    if (options->player_dir == nullptr) {
        MorkResult found = mork_core_player_folder(options->default_player_dir, sizeof options->default_player_dir);
        if (found == MorkResult_NoPlayerFolder) {
            fprintf(stderr, "the system names no folder for the player's key: give one with --player\n");
            return false;
        }
        if (found != MorkResult_Ok) {
            fprintf(stderr, "the system's folder for the player's key does not fit %zu bytes: give one with --player\n",
                    sizeof options->default_player_dir);
            return false;
        }
        options->player_dir = options->default_player_dir;
    }
    if (options->cache_dir == nullptr) {
        MorkResult found = mork_core_cache_folder(options->default_cache_dir, sizeof options->default_cache_dir);
        if (found == MorkResult_NoCacheFolder) {
            fprintf(stderr, "the system names no folder for the game's cache: give one with --cache\n");
            return false;
        }
        if (found != MorkResult_Ok) {
            fprintf(stderr, "the system's folder for the game's cache does not fit %zu bytes: give one with --cache\n",
                    sizeof options->default_cache_dir);
            return false;
        }
        options->cache_dir = options->default_cache_dir;
    }
    return true;
}

bool settings_load(const Options *options, MorkSettings *settings)
{
    char reason[REASON_CAPACITY] = "";
    uint64_t loading_ns = now_ns();
    if (mork_core_load_settings(options->content_dir, settings, reason, sizeof reason) != MorkResult_Ok) {
        fprintf(stderr, "the client's content is unusable: %s\n", reason);
        return false;
    }
    report_mark("settings-load", loading_ns);
    report_budget(&settings->memory_budget);
    if (options->actors_given) {
        /* --actors replaces the crowd after the content's validation, which bounded it beside the most of the
           server's actors the client draws. */
        if (!admission_table_fits(options->actors, settings->tuning.remote_actors)) {
            fprintf(stderr, "--actors %" PRIu32 " and the content's world.remote_actors %" PRIu32
                            " together pass the %" PRIu32 " actors a session draws at most\n",
                    options->actors, settings->tuning.remote_actors, (uint32_t)MORK_MAX_DRAWN_ACTORS);
            return false;
        }
        settings->tuning.actors = options->actors;
    }
    char build_id[MORK_BUILD_ID_BYTES];
    if (mork_core_build_id(build_id, sizeof build_id) != MorkResult_Ok) {
        fprintf(stderr, "the core did not name its build\n");
        return false;
    }
    VisitLog log = visit_log_to_stdout();
    visit_log_client(&log, build_id, settings->devtools.enabled != 0);
    return true;
}

bool options_for_play(const Options *options)
{
    return options->shot_path == nullptr && !options->ticks_given && options->capture_dir == nullptr;
}

uint64_t visit_ticks(const Options *options, const MorkSettings *settings)
{
    return options->ticks != 0 ? options->ticks : settings->visit_ticks;
}

/* What the core says of a key it cannot use, which may name the player's folder twice: in words,
   and in the command that mends it. */
constexpr size_t CORE_WHY_BYTES = 2 * PLAYER_FOLDER_BYTES + REASON_CAPACITY;

/* The start failure for the cause the core gave for a key it cannot use, which the player is told
   in content's words for that cause; MorkStartFailure_None for any other result. */
static MorkStartFailure key_failure(MorkResult started)
{
    switch (started) {
    case MorkResult_NoPlayerKey:
        return MorkStartFailure_KeyUnreadable;
    case MorkResult_PlayerKeyMalformed:
        return MorkStartFailure_KeyMalformed;
    case MorkResult_PlayerKeyExposed:
        return MorkStartFailure_KeyExposed;
    case MorkResult_PlayerFolderNotPrivate:
        return MorkStartFailure_PlayerFolderNotPrivate;
    default:
        return MorkStartFailure_None;
    }
}

bool host_open(Host *host, const Options *options, const MorkSettings *settings, HostFailure *failure)
{
    memset(host, 0, sizeof *host);
    *failure = (HostFailure){ .kind = MorkStartFailure_None, .result = MorkResult_Ok };
    char why[CORE_WHY_BYTES] = "";
    bool takes_picture = options->check_light || options->viewpoint_shots_dir != nullptr
                      || options->shot_path != nullptr || options->eyes_shot_path != nullptr;
    bool shade_in_step = options->check_light || (takes_picture && !settings->view.measured && !options->shade_async);
    MorkConfig config = {
        .net_threads = settings->net_threads,
        .worker_threads = settings->worker_threads,
        .link_latency_ms = options->latency_ms,
        .link_loss_permille = options->loss_permille,
        .link_seed = options->seed,
        .crash_log_path = options->crash_log,
        .player_dir = options->player_dir,
        .cache_dir = options->cache_dir,
        .remote_easing = settings->remote_easing,
        .input_lead_margin_ticks = settings->input_lead_margin_ticks,
        .pump = settings->pump,
        .profiling = settings->profiling,
        .content_cache_entries = settings->content_cache_entries,
        .view_offers = settings->view_offers,
        .check_pixels = options->check_light ? settings->view.render_width * settings->view.render_height : 0,
        .check_light_exponent = settings->view.light_exponent,
        .trust_key = options->trust_key,
        .shade_in_step = shade_in_step ? 1 : 0,
    };
    MorkFootprint footprint = {};
    MorkResult sized = mork_core_footprint(&config, &footprint);
    if (sized != MorkResult_Ok) {
        fprintf(stderr, "the core gave an error for the config (result %u)\n", (unsigned)sized);
        *failure = (HostFailure){ .kind = MorkStartFailure_ConfigError, .result = sized };
        return false;
    }
    host->block = report_block_fits("process", footprint.bytes) ? block_alloc(footprint.bytes, footprint.alignment)
                                                                : nullptr;
    if (host->block == nullptr) {
        fprintf(stderr, "no memory for the process block\n");
        failure->kind = MorkStartFailure_NoMemory;
        return false;
    }
    MorkResult started = mork_core_init(host->block, footprint.bytes, &config, &host->core, why, sizeof why);
    if (started != MorkResult_Ok) {
        host_close(host);
        MorkStartFailure key = key_failure(started);
        if (key != MorkStartFailure_None) {
            fprintf(stderr, "the player's key cannot be used: %s\n", why);
            failure->kind = key;
        } else {
            fprintf(stderr, "the core did not start (result %u)%s%s\n", (unsigned)started, why[0] != '\0' ? ": " : "",
                    why);
            *failure = (HostFailure){ .kind = MorkStartFailure_CoreNotStarted, .result = started };
        }
        return false;
    }
    host->block_bytes = footprint.bytes;
    report_block_frozen("process", host->block_bytes);
    return true;
}

/* Logs what the core's content cache could not tidy, which a call that succeeded leaves in `why`. */
static void log_untidy(const char *why)
{
    if (why[0] != '\0') {
        fprintf(stderr, "the content cache could not tidy:\n%s\n", why);
    }
}

bool host_load_content(Host *host, const Options *options, const char *assets_dir, HostFailure *failure)
{
    *failure = (HostFailure){ .kind = MorkStartFailure_None, .result = MorkResult_Ok };
    /* The reason of a failure and what the cache could not tidy, which the core writes whole. */
    char why[MORK_CACHE_WHY_BYTES] = "";
    MorkContentIdentity identity = {};
    uint64_t seeding_ns = now_ns();
    MorkResult seeded = mork_core_content_seed(host->core, options->content_dir, &identity, why, sizeof why);
    if (seeded == MorkResult_CacheUnusable) {
        fprintf(stderr, "the content cache in %s cannot be written: %s\n", options->cache_dir, why);
        failure->kind = MorkStartFailure_CacheUnusable;
        return false;
    }
    if (seeded != MorkResult_Ok) {
        fprintf(stderr, "the content is unusable: %s\n", why);
        return false;
    }
    report_mark("content-seed", seeding_ns);
    log_untidy(why);
    /* Its own content is no join's, so whether a failure would decline one is not read. */
    MorkDecline decline = MorkDecline_None;
    if (!host_hold_content(host, options, assets_dir, identity, &decline, why, sizeof why)) {
        fprintf(stderr, "the content is unusable: %s\n", why);
        return false;
    }
    return true;
}

bool host_release_content(Host *host, char *why, size_t why_bytes)
{
    if (host->content != nullptr) {
        if (mork_core_content_release(host->core) != MorkResult_Ok) {
            snprintf(why, why_bytes, "the core would not give the content block back");
            return false;
        }
        report_block_freed(host->content_bytes);
        host->content = nullptr;
    }
    block_free(host->content_block);
    host->content_block = nullptr;
    host->content_bytes = 0;
    return true;
}

bool host_hold_content(Host *host, const Options *options, const char *assets_dir, MorkContentIdentity identity,
                       MorkDecline *decline, char *why, size_t why_bytes)
{
    *decline = MorkDecline_None;
    if (!host_release_content(host, why, why_bytes)) {
        return false;
    }
    MorkFootprint footprint = {};
    uint64_t sizing_ns = now_ns();
    /* The content held before is given back above, so the budget leaves this one what it took. */
    if (mork_core_content_footprint(host->core, identity, options->content_dir, assets_dir, report_allowance(),
                                    &footprint, decline, why, why_bytes)
        != MorkResult_Ok) {
        return false;
    }
    report_mark("content-footprint", sizing_ns);
    log_untidy(why);
    host->content_block = block_alloc(footprint.bytes, footprint.alignment);
    if (host->content_block == nullptr) {
        snprintf(why, why_bytes, "no memory for the content block of %" PRIu64 " bytes", footprint.bytes);
        return false;
    }
    uint64_t loading_ns = now_ns();
    if (mork_core_content_load(host->core, host->content_block, footprint.bytes, identity, options->content_dir,
                               assets_dir, decline, why, why_bytes)
        != MorkResult_Ok) {
        block_free(host->content_block);
        host->content_block = nullptr;
        return false;
    }
    report_mark("content-load", loading_ns);
    log_untidy(why);
    host->content_bytes = footprint.bytes;
    host->content = mork_core_content(host->core);
    report_block_frozen("content", host->content_bytes);
    return true;
}

bool host_close(Host *host)
{
    if (host->core != nullptr) {
        MorkResult stopped = mork_core_shutdown(host->core);
        if (stopped != MorkResult_Ok) {
            /* The core may still run on the blocks, so they are leaked rather than freed under it. */
            fprintf(stderr, "the core did not shut down (result %u); its blocks are left allocated\n",
                    (unsigned)stopped);
            memset(host, 0, sizeof *host);
            return false;
        }
        report_block_freed(host->block_bytes);
        if (host->content != nullptr) {
            report_block_freed(host->content_bytes);
        }
    }
    block_free(host->content_block);
    block_free(host->block);
    memset(host, 0, sizeof *host);
    return true;
}
