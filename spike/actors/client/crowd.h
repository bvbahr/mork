#ifndef CROWD_H
#define CROWD_H

#include <stdbool.h>

#include "actors_core.h"

// The spike's scripted crowd: a fixed set of humanoids on flat ground, each driven by its own
// script of walking in circles, standing, attacking and flinching, all looking at the camera.
// Everything follows from the scenario time, so every run of it is the same.

enum { CROWD_MOB_COUNT = 3, CROWD_MAX_BONES = 24 };

typedef struct CrowdActor {
    ActorsHandle handle;
    ActorsPosition spawned_at;
    uint32_t kind;
    float speed;       // m/s; zero for a standing actor
    float turn_rate;    // rad/s of heading, so walkers go round in circles
    float heading0;
    float attack_every; // s between attacks; zero for none
    float flinch_every; // s between flinches; zero for none
    float phase;        // s; staggers the actor's script against the others'
} CrowdActor;

typedef struct Crowd {
    ActorsCore *core;
    CrowdActor *actors;
    int count;
    double time;
    ActorsPosition origin; // the low corner of the crowd's square
    float side;            // metres
} Crowd;

// Loads the mobs from `mobs_dir` and spawns `count` actors in a square at `origin`. False, with
// the reason printed, when the core refuses.
bool crowd_create(Crowd *crowd, const char *mobs_dir, int count, ActorsPosition origin);
void crowd_destroy(Crowd *crowd);

// The scripts' inputs for the next `dt` seconds, heads toward `camera` as last seen. Separate
// from the pump so the two can be timed apart.
void crowd_script(Crowd *crowd, float dt);

// Advances and composes every actor; the view it leaves is valid until the next pump.
bool crowd_pump(Crowd *crowd, float dt, ActorsPosition camera);

ActorsView crowd_view(const Crowd *crowd);

const char *crowd_kind_name(uint32_t kind);

// The first actor of `kind` that only stands and looks, for the head-following shot.
int crowd_first_standing(const Crowd *crowd, uint32_t kind);

#endif
