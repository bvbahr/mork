#ifndef MORK_CLIENT_PLANTS_TRIAL_H
#define MORK_CLIENT_PLANTS_TRIAL_H

#include <stdint.h>

#include "camera.h"
#include "mork_core.h"
#include "plants_scene.h"

/* A trial, never merged: pictures of new ways to show damage and aim on a tree or a rock, from the real
   client. The environment turns it on and says everything, so that the client without it is the client:

   MORK_TRIAL_SHOTS   a text file, a shot a line (plants_trial_load), flown in place of the content's
                      viewpoints once the world is in, each saved in the --viewpoint-shots folder;
   MORK_TRIAL_MESHES  the broken shapes `tools/plants/damage_gen.mjs` makes.

   The plant nearest a shot's target is the struck one, whatever the server says of it: its choice,
   stage and aim are the shot's, and the side the blows come from is where the camera stands. */

constexpr uint32_t PLANTS_TRIAL_SHOTS = 512;

typedef enum {
    /* The band and the grey of today. */
    PLANTS_TRIAL_TODAY,
    PLANTS_TRIAL_BREAKS,
    PLANTS_TRIAL_CRACKS,
    PLANTS_TRIAL_CHIPS,
    PLANTS_TRIAL_OWN,
} PlantsTrialChoice;

/* The ways of showing the plant aimed at, as bits. */
enum {
    PLANTS_TRIAL_AIM_GREY = 1,
    PLANTS_TRIAL_AIM_BRIGHT = 2,
    PLANTS_TRIAL_AIM_LINE = 4,
    PLANTS_TRIAL_AIM_DARK_LINE = 8,
};

typedef struct PlantsTrialShot {
    char name[96];
    /* World metres. */
    double eye[3];
    double target[3];
    PlantsTrialChoice choice;
    uint32_t stage;
    uint32_t aim;
    /* The blows' side, degrees round from where the camera stands. */
    float side;
    /* How the ground about the plant rises, metres a metre toward +x and +z. */
    float slope[2];
    /* Measures the ground under `eye` instead of taking a picture. */
    bool probe;
    /* Lists the plants near the target too. */
    bool list;
} PlantsTrialShot;

/* A broken shape: `count` vertices from `first` of the trial's own buffer, for one shape, choice, stage and
   the side of `sides` the blows come from. */
typedef struct PlantsTrialMesh {
    uint32_t shape;
    uint32_t choice;
    uint32_t stage;
    uint32_t side;
    uint32_t first;
    uint32_t count;
} PlantsTrialMesh;

typedef struct PlantsTrial {
    bool on;
    bool done;
    PlantsTrialShot *shots;
    uint32_t count;
    uint32_t at;
    uint32_t frames;
    PlantsTrialMesh *meshes;
    uint32_t mesh_count;
    uint32_t sides;
    PlantVertex *vertices;
    uint32_t vertex_count;
    /* The struck plant as this frame's scene found it. */
    struct {
        bool found;
        /* Metres from the shot's target. */
        float off;
        PlantInstanceGpu instance;
        uint8_t shape;
        bool far;
    } struck;
} PlantsTrial;

extern PlantsTrial plants_trial;

/* Reads what the environment names; the trial stays off when it names nothing. False, after saying why,
   when it cannot. */
bool plants_trial_load(void);

/* The shot being taken, or null. */
const PlantsTrialShot *plants_trial_shot(void);

/* Places the shot's camera, its lens as it was. */
void plants_trial_camera(Camera *camera);

/* Has the player's beam shine from the camera, as it does from the eyes of the player who stands there. */
void plants_trial_beam(MorkBeam *beam, const Camera *camera);

/* Takes the instance for the struck plant's when it is the nearest the shot's target yet: true, and it is
   then not drawn with the others. */
bool plants_trial_take(const Camera *camera, const MorkPlantInstance *plant, const PlantInstanceGpu *instance,
                       bool far);

/* The broken shape of the struck plant under the shot, or null for the whole one. */
const PlantsTrialMesh *plants_trial_mesh(void);

/* The blows' middle on the struck plant, in its own frame, in metres, and the way they come from. */
void plants_trial_blow(const PlantMeshEntry *mesh, float at[static 3], float from[static 3]);

/* Whether the shot's frame just drawn is to be saved; moves on to the next once it was. */
bool plants_trial_due(bool settled);
void plants_trial_next(void);

#endif
