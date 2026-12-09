#ifndef MORK_CLIENT_CROWD_H
#define MORK_CLIENT_CROWD_H

#include <stdint.h>

#include "mork_core.h"

/* A crowd to measure the actors with: humanoids on a jittered grid, some standing, some walking in
   circles, some attacking or flinching now and then, every head turned toward the camera. Its
   actors mix the core's kinds, or are all of the one kind content names. The same count and kind
   always make the same crowd, so runs compare. It drives the core's actors through the C API, as
   the game's own systems will. */

typedef struct CrowdActor {
    MorkActorHandle handle;
    float heading;
    /* Radians a second; 0 for one that does not turn. */
    float turn_rate;
    float speed;
    /* Seconds between attacks and between flinches; 0 for never. */
    float attack_every;
    float flinch_every;
    /* Seconds this actor's events are offset by, so they do not all fire together. */
    float phase;
} CrowdActor;

/* Where a head is asked to turn, gathered from one view before any call can invalidate it. */
typedef struct CrowdGlance {
    MorkActorHandle handle;
    float yaw;
} CrowdGlance;

typedef struct Crowd {
    MorkCore *core;
    CrowdActor *actors;
    CrowdGlance *glances;
    uint32_t count;
    /* The kind every actor is, or MORK_ACTOR_KIND_MIXED for a mix of the core's kinds. */
    uint32_t kind;
    double time;
    /* The grid's centre on the ground, and its side in metres. */
    MorkPosition centre;
    float side;
} Crowd;

/* Makes room for a crowd of `count`, none too, all of `kind` or of mixed kinds (MorkSettings::actor_kind), at
   load, so that nothing allocates once play starts. False, after saying why on stderr, when there
   is no memory for it. */
bool crowd_alloc(Crowd *crowd, uint32_t count, uint32_t kind);
void crowd_free(Crowd *crowd);

/* Spawns the crowd on a grid whose low corner is `corner`, into a session
   that has room for it. False, after saying why on stderr, on any error. */
bool crowd_spawn(Crowd *crowd, MorkCore *core, MorkPosition corner);

/* Tells every actor what to do over the next `dt` seconds, from where the last pump placed them. */
bool crowd_script(Crowd *crowd, float dt);

#endif
