#ifndef MORK_CLIENT_ACTORS_SCENE_H
#define MORK_CLIENT_ACTORS_SCENE_H

#include <stdint.h>

#include "actors_render.h"
#include "crowd.h"
#include "launch.h"
#include "mork_core.h"

/* The actors the windowed client shows: it lends the core a content block for the kinds, and once a
   session holds a table it spawns a crowd there, drives it, has the core compose it for the
   camera's eye, and draws it. When the session ends the last frame composed stays drawn. The
   content block is the client's, freed only after the core is shut down. */

typedef struct ActorsScene {
    MorkCore *core;
    const MorkViewSettings *lit_as;
    void *content_block;
    uint64_t content_bytes;
    /* Whether the crowd was spawned. */
    bool started;
    Crowd crowd;
    /* The actors the session's table holds at most: the crowd and the other players. */
    uint32_t capacity;
    ActorsRenderer renderer;
    /* The frame's composed actors, while `composed`: borrowed from the core until its next actor
       call, so uploaded in the same frame, and then let go. */
    MorkActorsView view;
    bool composed;
} ActorsScene;

/* Whether this client can show actors at all, after saying on stdout why not: a backend with no
   actor shaders, or no unpacked assets to load the kinds from, leaves them out of the session
   rather than failing a client that has no use for them. Call once the graphics context exists. */
bool actors_scene_possible(const Options *options);

/* Loads the kinds into a content block, before any session that holds actors is sized, and makes
   room for a crowd of `count`, of `kind` (crowd.h), and `remotes` other players the server tells
   of, lit and fogged as `view` says, which must outlive the scene. False, after saying why on
   stderr, when the content or the core gives an error. */
bool actors_scene_load(ActorsScene *scene, MorkCore *core, const Options *options, uint32_t count,
                       uint32_t kind, uint32_t remotes, const MorkViewSettings *view);

/* One frame's actors, before the frame's passes, while a session holds them: the first call spawns
   them with their grid's low corner at `corner`. Then they are told what to do over `dt` seconds
   and composed as seen from `eye`. False, after saying why on stderr, on any error. */
bool actors_scene_update(ActorsScene *scene, MorkPosition corner, float dt, const MorkPosition *eye);

/* With no actor call since the update, among the frame's uploads (gpu.h): this frame's composition,
   if there is one. */
void actors_scene_upload(ActorsScene *scene);

/* Inside the world's pass: the actors last uploaded, once there are any. */
void actors_scene_draw(const ActorsScene *scene, const Camera *camera, float aspect);

/* Prints the load the last upload drew, as `actors: <n> drawn, <t> triangles, <b> bones`, when the
   scene has started. */
void actors_scene_report(const ActorsScene *scene);

/* After the core is shut down: the content block and the crowd go back to the heap. */
void actors_scene_release(ActorsScene *scene);

#endif
