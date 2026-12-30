#ifndef MORK_CLIENT_ACTORS_SCENE_H
#define MORK_CLIENT_ACTORS_SCENE_H

#include <stdint.h>

#include "actors_render.h"
#include "launch.h"
#include "mork_core.h"

/* The actors the windowed client shows: once a session holds a table for the kinds the content block
   holds (host_load_content), it has the core stand a crowd there, which the core scripts itself,
   has the core compose it for the camera's eye, and draws it. When the session ends the last frame
   composed stays drawn. */

/* How far off the player, measured level, one of the server's actors has come to it, in metres. */
constexpr float ARRIVED_M = 3.0f;
/* Of ten of the server's actors but the player's own, how many must have come to it for them to have arrived. */
constexpr uint32_t ARRIVED_IN_TEN = 9;

/* The fewest and the most of a count over frames. */
typedef struct ActorsSpread {
    uint64_t fewest;
    uint64_t most;
} ActorsSpread;

typedef struct ActorsScene {
    MorkCore *core;
    const MorkViewSettings *lit_as;
    LightCheckShading check;
    /* Whether the crowd stands in the session's table. */
    bool stood;
    /* The crowd's size, and the kind every actor is, or MORK_ACTOR_KIND_MIXED for a mix of the core's kinds. */
    uint32_t crowd_count;
    uint32_t crowd_kind;
    /* How many of the crowd are of each kind when the content states the mix by kind, and then `crowd_counted`. */
    uint32_t crowd_counts[MORK_MAX_ACTOR_KINDS];
    bool crowd_counted;
    /* The crowd grid's side, or its bands' width, in metres, once stood. */
    float crowd_side;
    ActorsRenderer renderer;
    /* The actors drawn after each upload of the measured window's frames: how many frames, and the fewest and the
       most in all, at each level and posed afresh by the frame's pump (actors_scene_window_frame). */
    uint64_t window_frames;
    ActorsSpread window_drawn;
    ActorsSpread window_levels[MORK_MAX_ACTOR_LEVELS];
    ActorsSpread window_posed;
    /* The server's actors but the players that each frame's pump carried over the ground, at a walk or faster: none in
       a frame without a pump. */
    ActorsSpread window_carried;
    /* The actors submitted to the GPU, those the view may see, in all and at each level, their vertices and triangles,
       and of the actors those in a live beam that walked on the GPU for want of a valid shade record. */
    ActorsSpread window_submitted;
    ActorsSpread window_submitted_levels[MORK_MAX_ACTOR_LEVELS];
    ActorsSpread window_vertices;
    ActorsSpread window_triangles;
    ActorsSpread window_walked;
    /* Across every frame uploaded in the run: how many submitted actors in a live beam walked on the GPU
       for want of a valid shade record, so timed runs without a measured window report it too. */
    uint64_t walked_frames;
    uint64_t walked_total;
    ActorsSpread walked;
    /* The actors whose feet were on the picture and were not submitted. */
    ActorsSpread window_left_out;
    /* The crowd's actors, or with no crowd the server's but the players, at the nearest level that a beam lit in each
       of those frames, and of those the ones not submitted. */
    ActorsSpread window_beamed;
    ActorsSpread window_beamed_left_out;
    /* The server's actors but the player's own that stood within ARRIVED_M of it in each of those frames. */
    ActorsSpread window_arrived;
    /* Those of the frames in which at least ARRIVED_IN_TEN in ten of them did. */
    uint64_t window_arrived_frames;
    /* The rows the frame's pump posed afresh, as of its upload: none when the frame made no pump. */
    uint32_t posed;
    /* Whether the frame made a pump, as of its upload. */
    bool pumped;
    /* The frame's composed actors, while `composed`: borrowed from the core until its next actor
       call, so uploaded in the same frame, and then let go. */
    MorkActorsView view;
    bool composed;
} ActorsScene;

/* Whether `arrived` of the server's actors are at least ARRIVED_IN_TEN in ten of a frame's `drawn` but the player's
   own. */
bool actors_scene_arrived(uint32_t arrived, uint64_t drawn);

/* The asset folder the content's kinds are loaded from (host_load_content), in `assets_dir`, when
   `wanted` actors are to be drawn: nullptr, after saying on stdout why, when this client cannot show
   them, as there are no unpacked assets at the default folder, leaves them out of the session rather
   than failing a client that has no use for them. False, after saying why on stderr, when --assets
   names a folder that is not there. */
bool actors_scene_assets(const Options *options, bool wanted, const char **assets_dir);

/* Holds a crowd of `count`, of the mix `content` states (MorkContent::actor_kind or ::actor_counts),
   lit and fogged as `view` says, which must outlive the scene, and drawn as `check` says for the light
   check; the scene draws the table the session holds, which the server's players share with the crowd.
   False, after saying why on stderr, when the crowd's counts by kind do not add up to `count`. */
bool actors_scene_init(ActorsScene *scene, MorkCore *core, uint32_t count, const MorkContent *content,
                       const MorkViewSettings *view, LightCheckShading check);

/* Has the crowd, not yet stood, be of the mix `content` states from now on, as once the client holds a
   server's content. */
void actors_scene_rekind(ActorsScene *scene, const MorkContent *content);

/* What a plan of the next session is to count of the actors' arrays in the client's memory, into `limits`: those of
   the content now held, a slot and for its kinds. Into `held` the bytes of the arrays held now, which that session
   keeps or lets go before it makes its own, so that the plan's allowance is to count them as free. False, after
   saying why on stderr, when the core gives an error. */
bool actors_scene_limits(ActorsScene *scene, MorkSessionLimits *limits, uint64_t *held);

/* Makes what the session whose table has `slots` draws with, before it opens: the arrays, which it reports frozen
   (report.h), and the GPU's resources (actors_render_hold). Kept as it is when it was made for these slots and the
   load of content now held; else what was made is let go first. False, holding none, after saying why on stderr,
   when the core gives an error, there is no memory or the GPU refuses. */
bool actors_scene_hold(ActorsScene *scene, uint32_t slots);

/* The session whose table the crowd stands in is ending: the next update stands it in the next session's. */
void actors_scene_new_session(ActorsScene *scene);

/* One frame's actors, before the frame's passes, while a session holds them: the first call stands
   them with their grid's low corner at `corner`. Then the core scripts the crowd over `dt` seconds
   and composes the actors as seen from `eye`, the player's own drawn as seen from its eyes when the
   camera is in them, `first_person`, or whole when it is nullptr. False, after saying why on stderr,
   on any error. */
bool actors_scene_update(ActorsScene *scene, MorkPosition corner, float dt, const MorkPosition *eye,
                         const MorkFirstPersonEye *first_person);

/* With no actor call since the update, among the frame's uploads (gpu.h): this frame's composition,
   if there is one, and of the actors last composed those `camera` may see, the camera of the frame's
   draw, after the frame's beams are uploaded (`beams_live` being the live beam mask). False, after saying
   why on stderr, when the core gives an error. */
bool actors_scene_upload(ActorsScene *scene, const Camera *camera, float aspect, uint64_t beams_live);

/* For each frame of an open measured window, after its upload: counts the actors the renderer holds drawn, in all
   and at each level, those submitted to the GPU likewise, with their vertices and triangles, those on the picture
   that were not, those of the submitted in a live beam that walked on the GPU for want of a valid shade record, those
   the pump posed afresh, those of the server's but the players it carried over the ground, those of the crowd, or
   with no crowd of the server's but the players, at the nearest level that a beam lights as seen from `eye`, and
   those of the server's that have come within ARRIVED_M of the player's own, so that the report says the fewest and
   the most over the window and not only the last frame's.
   False, after saying why on stderr, when the core gives an error. */
bool actors_scene_window_frame(ActorsScene *scene, const MorkPosition *eye);

/* Inside the world's pass: the actors last uploaded, once there are any, lit by the carried lights
   `seen` lists from `carried` and the beams `beamed` lists from `beams`. */
void actors_scene_draw(const ActorsScene *scene, const Camera *camera, float aspect, const SkyUniforms *sky,
                       const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                       const BeamUniforms *beamed, const ShadeUniforms *shade);

/* Prints the load the last upload drew, as `actors: <n> drawn, <v> vertices, <t> triangles, <d> draws,
   <b> bones`, the vertices, triangles and draws being those submitted, and `actors: <n> submitted`,
   `actors: walked <fewest> to <most> (<total> over <n> frames)` when any upload ran, then
   `actors: kind <k> drawn <n>` for each kind and `actors: level <l> drawn <n>` for each level with any drawn, when
   the renderer is made; then, when a measured window counted any,
   `actors: window drawn <fewest> to <most> over <n> frames`, `actors: window level <l> drawn <fewest> to <most>` and
   `actors: window level <l> submitted <fewest> to <most>` for each level drawn in any of them,
   `actors: window submitted <fewest> to <most>`,
   `actors: window vertices <fewest> to <most>`, `actors: window triangles <fewest> to <most>`,
   `actors: window left out <fewest> to <most>`, `actors: window walked <fewest> to <most>`, `actors: window posed <fewest> to <most>`,
   `actors: window carried <fewest> to <most>`, `actors: window beamed <fewest> to <most>`,
   `actors: window beamed-left-out <fewest> to <most>` and
   `actors: window arrived <fewest> to <most> with 9 in 10 over <n> frames`, the frames in which at least nine in ten had
   come. */
void actors_scene_report(const ActorsScene *scene);

/* After the core is shut down: the renderer's resources go back. */
void actors_scene_release(ActorsScene *scene);

#endif
