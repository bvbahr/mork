#ifndef MORK_CLIENT_LAUNCH_H
#define MORK_CLIENT_LAUNCH_H

#include <stdint.h>

#include "mork_core.h"
#include "plants_scene.h"

/* What both clients do before the first frame: read the command line and the content, and give the
   core the block it lives in. */

constexpr size_t PLAYER_FOLDER_BYTES = 1024;
constexpr size_t CACHE_FOLDER_BYTES = 1024;
/* A reason that names no path. */
constexpr size_t REASON_CAPACITY = 256;

/* The part of the world whose light a check run darkens on purpose (--check-darken). */
typedef enum CheckDarken {
    CHECK_DARKEN_NONE,
    CHECK_DARKEN_TERRAIN,
    CHECK_DARKEN_ACTORS,
    CHECK_DARKEN_PLANTS,
    /* The plants again, by leaving a flashlight's light off them alone. */
    CHECK_DARKEN_PLANTS_BEAM,
    /* And by leaving the light of the world's blocks off them. */
    CHECK_DARKEN_PLANTS_LAMP,
} CheckDarken;

typedef struct Options {
    const char *address;
    /* The folder client.json is read from. */
    const char *content_dir;
    /* The player's folder: their key, which is who they are to every server, and the servers they
       trust. The user's own unless --player names another, as a test's player or a second
       player on one machine needs. */
    const char *player_dir;
    char default_player_dir[PLAYER_FOLDER_BYTES];
    /* The user's cache folder, where the content cache keeps the content the client plays: the
       user's own unless --cache names another. */
    const char *cache_dir;
    /* --trust-key: the key, as text, that whoever launched the client vouches for; the core trusts a
       server offering it at an address the player has no pin for without asking. Nullptr for none. */
    const char *trust_key;
    char default_cache_dir[CACHE_FOLDER_BYTES];
    /* Where fatal signals and core panics leave their report; nullptr for nowhere. */
    const char *crash_log;
    /* Written by the windowed client once the visit is done; nullptr for none. */
    const char *shot_path;
    /* The folder the windowed client writes each content viewpoint's shot to, as `<viewpoint>.png`,
       as its camera holds the viewpoint; nullptr for none. A client asked for them flies every
       viewpoint before it quits, so it must not be run for play (options_for_play). */
    const char *viewpoint_shots_dir;
    /* --capture: the folder the windowed client writes what it gives the GPU to (capture.h), a
       scripted run that flies the capture's flight in place of the content's path; nullptr for none. */
    const char *capture_dir;
    /* --capture-still: the capture is its first frame alone, with no flight, for a view that only
       its picture is wanted of. */
    bool capture_still;
    /* The UI's buttons the windowed client presses by itself, by the verbs they ask for, and the
       keys, as `key:<name>`, comma separated and in order, each once such a button is up or the UI
       would take the key: the scenarios play the player's part with it. The visit stays in the
       world until all are taken. Nullptr for none. */
    const char *ui_clicks;
    /* The folder the windowed client writes a shot of the UI to, as `<stage>.png`, or for a key
       `<stage>-<step>-<key>.png`, as each of those steps presses its button or key: what the
       screen shows before the step acts on it; nullptr for none. */
    const char *ui_shots_dir;
    /* Frames each of those buttons is left up, and each of those keys waits, before it is pressed, so that a run
       measures the UI with a screen up, or lets the world come in, as long as it asks. A step ending
       `@FRAMES` waits that many instead, and the step `stand` presses nothing and lets the `--hold` keys
       go. */
    uint32_t ui_hold_frames;
    /* Server ticks between the blocks the client breaks, and between those it places, by itself at
       what its player looks at: the scenarios play the player's part with them, the windowed
       client's and, for others to watch, the headless client's. 0 for none. */
    uint32_t break_every;
    uint32_t place_every;
    /* Ticks a visit listens to; 0 leaves it to the content. Whether --ticks was given is
       `ticks_given`, whatever its value: the windowed client given neither it nor --shot or
       --capture is asked for play (options_for_play), and one given --ticks 0 is not. Content that measures a viewpoint
       refuses --ticks, as its window ends the visit. */
    uint64_t ticks;
    bool ticks_given;
    uint32_t latency_ms;
    uint32_t loss_permille;
    uint64_t seed;
    /* The headless client crashes on purpose in the middle of the visit, to show the crash log. */
    bool crash_test;
    /* The windowed client refuses the first terrain store it is asked for, as a GPU out of memory does: the
       scenarios see what a join does that ends for it. */
    bool refuse_store;
    /* The client's player, driven as a player at the keys drives one, which the headless client
       tells the server every tick of the visit so that others see it: the scenarios play pitched and
       walking players with it, the windowed client's seen from its eyes (`eyes_shot_path`).
       `pitch_turns` is how far above level it looks, in turns (below when negative); `held_keys` the
       keys it holds, a bit for each WalkKey, from once it first stands on the ground; `pace` how far
       it pushes the movement keys, a share of the way (walk.h), 1 unless given; `hand` the kit slot
       it takes into its hand once it is in the world, while `hand_given`. Any of them sets `walks`;
       without it, or builds, the headless client tells the server nothing. `pitch_given` says
       --pitch was given, which holds a builder's pitch where it would otherwise look down at the
       ground ahead (dig.h). */
    float pitch_turns;
    uint32_t held_keys;
    float pace;
    /* How far a player that holds forward goes before it walks back, and back again at its start
       (walk_shuttle), 0 for no turning; and the frame interval above which the windowed client counts a
       frame over in the lines it prints for each stretch of that walk (stretches.h), 0 for no lines. */
    uint32_t shuttle_m;
    uint32_t stretch_over_us;
    /* The times the window's client leaves and joins again, each once its view has settled; 0 for none. */
    uint32_t rejoins;
    uint8_t hand;
    bool hand_given;
    bool walks;
    bool pitch_given;
    /* The unpacked skelly-assets the actors are loaded from: --assets, which must then exist, else
       the default beside the client, without which it plays with no actors (`assets_given`). */
    const char *assets_dir;
    bool assets_given;
    /* With --eyes PATH the windowed client's scripted run (--shot or --ticks) sees from the player's
       eyes, as a run for play does, its own body drawn below them, and flies no viewpoint. Once the
       visit has heard its ticks, with its session still held, it saves the world's picture there,
       then its visit ends as any scripted run's: the scenarios shoot the first-person view with it.
       Nullptr for none. */
    const char *eyes_shot_path;
    /* Actors the session holds and the windowed client draws, when given, in place of the content's. */
    uint32_t actors;
    bool actors_given;
    /* With --check-light the windowed client judges each viewpoint's shot by the never-darker check
       (light_check.h), and fails the run where a pixel is darker than the sim, one in front of a slant is
       brighter than any light that reaches it, a limb-shade record is wrong, or no frame at the viewpoint settles; it needs --viewpoint-shots. --check-darken
       terrain|actors|plants|plants-beam|plants-lamp darkens that part's light on purpose, or leaves a flashlight's or
       the world's blocks' off the plants, so that a test sees the check fail. */
    bool check_light;
    CheckDarken check_darken;
    /* With --settle a scripted visit waits for its view to settle (settle.h) before builders
       build and before the visit's ticks and window figures are counted. */
    bool settle;
    /* With --shade-async a scripted picture run keeps flashlight shading on the worker pool rather
       than shading in step on the main thread, as measured runs do. Refused with --check-light. */
    bool shade_async;
    /* --cracks: the cracks the windowed client gives its own table every frame, as a run that times or
       shoots them has them, the first `crack_count`. */
    MorkCrack cracks[MORK_CRACKS_SHOWN];
    uint32_t crack_count;
    /* --struck: damaged plants, likewise, the first `struck_count`; --aimed-plant: the one plant drawn as aimed at. */
    MorkStruckPlant struck[MORK_CRACKS_SHOWN];
    uint32_t struck_count;
    bool has_aimed_plant;
    PlantPlace aimed_plant;
} Options;

/* Returns false, after saying why on stderr, when the command line is not usable. */
bool options_parse(Options *options, int argc, char **argv, const char *default_crash_log);

/* The client's content, as the core read and validated it, with the actors the command line gives.
   False, after saying why on stderr, when it is unusable. */
bool settings_load(const Options *options, MorkSettings *settings);

/* Whether the command line asks for play: it gives neither --shot nor --ticks, whatever the value
   of --ticks. The windowed client then runs for play unless the content measures a viewpoint
   (window_main.c's for_play): the camera is the player's eyes, and the visit stays in the world
   until the player quits, as leaving would end the session under their keys. Any other run is a
   scenario's, whose camera flies the content's viewpoints. */
bool options_for_play(const Options *options);

/* Ticks a visit listens to: the command line's, else the content's. */
uint64_t visit_ticks(const Options *options, const MorkSettings *settings);

typedef struct Host {
    void *block;
    uint64_t block_bytes;
    MorkCore *core;
    /* The content block, once host_load_content has filled it, and the content the core holds in
       it (mork_core_content), borrowed until the core is shut down. */
    void *content_block;
    uint64_t content_bytes;
    const MorkContent *content;
} Host;

/* Why host_open did not start the core, as data: the player's words for it are the content's
   (MorkSettings.start_failure_texts), the core's own on stderr. */
typedef struct HostFailure {
    MorkStartFailure kind;
    /* What the core answered, where that code is all the player can pass on of why
       (MorkStartFailure_ConfigError, MorkStartFailure_CoreNotStarted); MorkResult_Ok otherwise.
       The player's folder, for each of the key's failures (MorkStartFailure_KeyUnreadable,
       _KeyMalformed, _KeyExposed, _PlayerFolderNotPrivate), is the options' player_dir; the
       cache folder, for MorkStartFailure_CacheUnusable, is on stderr with the system's error. */
    MorkResult result;
} HostFailure;

/* Starts the core. False, after saying why on stderr, in the core's words when it gave any, and
   which failure it was in `failure`, when it did not start. */
bool host_open(Host *host, const Options *options, const MorkSettings *settings, HostFailure *failure);
/* Seeds the content cache with the client's content from its --content folder, and loads it from
   there, by its identity, into a content block of its own, with the actor kinds from the unpacked
   assets in `assets_dir`, or none when it is nullptr, before the core connects: the core judges a
   server, and holds a session's world, by it. False, after saying why on stderr, when the content
   or the core gives an error; `failure` says MorkStartFailure_CacheUnusable when the cache cannot
   be written, which the player is shown, and MorkStartFailure_None for any other. */
bool host_load_content(Host *host, const Options *options, const char *assets_dir, HostFailure *failure);
/* Gives back the content the core holds and its block, if any. False, with the words in `why`, when the core refuses,
   which leaves the host holding it. */
bool host_release_content(Host *host, char *why, size_t why_bytes);
/* Releases the content the core holds, if any, and loads the content `identity` from the cache in its
   place, into a content block of its own, as a join's content stage asks: the client's own files
   from its --content folder, the actor kinds from `assets_dir` or none. False when it cannot, with
   the load's reason in `decline` (MorkDecline_None for a failure that is no reason to decline a
   join, as no memory, or a release the core refuses, which is the client's own state and nothing
   of the server's content) and its words, which name the client's folders, in `why`; the host then
   holds no content, save after a refused release, which leaves it holding what it held. */
bool host_hold_content(Host *host, const Options *options, const char *assets_dir, MorkContentIdentity identity,
                       MorkDecline *decline, char *why, size_t why_bytes);
/* Stops the core and frees its blocks. Safe on a host that did not open. False when the core did
   not stop: it may still run on every block it was given, so none of them may be freed. */
bool host_close(Host *host);

#endif
