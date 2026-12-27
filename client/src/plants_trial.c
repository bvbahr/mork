#include "plants_trial.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

PlantsTrial plants_trial;

constexpr uint32_t TRIAL_MAGIC = 0x4c525450u;
/* Frames a shot's camera stands before it is taken: the plants' columns come from the workers. */
constexpr uint32_t TRIAL_FRAMES = 4;
/* The struck plant stands this near the target. */
constexpr float TRIAL_NEAR_M = 0.8f;

static bool load_shots(const char *path)
{
    FILE *file = fopen(path, "r");
    if (file == nullptr) {
        fprintf(stderr, "trial: cannot read %s\n", path);
        return false;
    }
    plants_trial.shots = calloc(PLANTS_TRIAL_SHOTS, sizeof *plants_trial.shots);
    char line[512];
    while (plants_trial.shots != nullptr && fgets(line, sizeof line, file) != nullptr) {
        if (line[0] == '#' || line[0] == '\n') {
            continue;
        }
        if (plants_trial.count == PLANTS_TRIAL_SHOTS) {
            fprintf(stderr, "trial: more than %u shots\n", PLANTS_TRIAL_SHOTS);
            break;
        }
        PlantsTrialShot *shot = &plants_trial.shots[plants_trial.count];
        char choice = 0;
        char aim[8] = "";
        /* NOLINTNEXTLINE(cert-err34-c) */
        int read = sscanf(line, "%95s %lf %lf %lf %lf %lf %lf %c %u %7s %f %f %f", shot->name, &shot->eye[0],
                          &shot->eye[1], &shot->eye[2], &shot->target[0], &shot->target[1], &shot->target[2], &choice,
                          &shot->stage, aim, &shot->side, &shot->slope[0], &shot->slope[1]);
        if (read != 13 || shot->stage > 3) {
            fprintf(stderr, "trial: not a shot: %s", line);
            fclose(file);
            return false;
        }
        shot->choice = choice == 'A'   ? PLANTS_TRIAL_BREAKS
                       : choice == 'B' ? PLANTS_TRIAL_CRACKS
                       : choice == 'C' ? PLANTS_TRIAL_CHIPS
                       : choice == 'D' ? PLANTS_TRIAL_OWN
                                       : PLANTS_TRIAL_TODAY;
        shot->probe = choice == '?';
        shot->list = choice == '!';
        shot->aim = (strchr(aim, 'g') != nullptr ? PLANTS_TRIAL_AIM_GREY : 0u)
                    | (strchr(aim, 'b') != nullptr ? PLANTS_TRIAL_AIM_BRIGHT : 0u)
                    | (strchr(aim, 'l') != nullptr ? PLANTS_TRIAL_AIM_LINE : 0u)
                    | (strchr(aim, 'd') != nullptr ? PLANTS_TRIAL_AIM_DARK_LINE : 0u);
        plants_trial.count++;
    }
    fclose(file);
    return plants_trial.count > 0;
}

static bool load_meshes(const char *path)
{
    FILE *file = fopen(path, "rb");
    if (file == nullptr) {
        fprintf(stderr, "trial: cannot read %s\n", path);
        return false;
    }
    /* As damage_gen.mjs writes it, on a little-endian machine. */
    uint32_t head[4] = {};
    bool ok = fread(head, sizeof head, 1, file) == 1 && head[0] == TRIAL_MAGIC;
    if (ok) {
        plants_trial.sides = head[1];
        plants_trial.mesh_count = head[2];
        plants_trial.vertex_count = head[3];
        plants_trial.meshes = calloc(head[2], sizeof *plants_trial.meshes);
        plants_trial.vertices = calloc(head[3], sizeof *plants_trial.vertices);
        ok = plants_trial.meshes != nullptr && plants_trial.vertices != nullptr
             && fread(plants_trial.meshes, sizeof *plants_trial.meshes, head[2], file) == head[2]
             && fread(plants_trial.vertices, sizeof *plants_trial.vertices, head[3], file) == head[3];
    }
    fclose(file);
    if (!ok) {
        fprintf(stderr, "trial: %s is not the trial's meshes\n", path);
    }
    return ok;
}

bool plants_trial_load(void)
{
    const char *shots = getenv("MORK_TRIAL_SHOTS");
    if (shots == nullptr) {
        return true;
    }
    const char *meshes = getenv("MORK_TRIAL_MESHES");
    plants_trial.on = load_shots(shots) && (meshes == nullptr || load_meshes(meshes));
    return plants_trial.on;
}

const PlantsTrialShot *plants_trial_shot(void)
{
    return plants_trial.on && !plants_trial.done && plants_trial.at < plants_trial.count
               ? &plants_trial.shots[plants_trial.at]
               : nullptr;
}

void plants_trial_camera(Camera *camera)
{
    const PlantsTrialShot *shot = plants_trial_shot();
    double length = 0.0;
    double way[3];
    for (int axis = 0; axis < 3; axis++) {
        double chunk = floor(shot->eye[axis] / MORK_CHUNK_EDGE_METRES);
        camera->eye.chunk[axis] = (int32_t)chunk;
        camera->eye.offset[axis] = (float)(shot->eye[axis] - chunk * MORK_CHUNK_EDGE_METRES);
        way[axis] = shot->target[axis] - shot->eye[axis];
        length += way[axis] * way[axis];
    }
    length = sqrt(length);
    for (int axis = 0; axis < 3; axis++) {
        camera->forward[axis] = (float)(way[axis] / length);
    }
}

void plants_trial_beam(MorkBeam *beam, const Camera *camera)
{
    for (int axis = 0; axis < 3; axis++) {
        beam->eye[axis] =
            (float)(camera->eye.chunk[axis] - beam->frame[axis]) * (float)MORK_CHUNK_EDGE_VOXELS
            + camera->eye.offset[axis] * (float)MORK_CHUNK_EDGE_VOXELS / (float)MORK_CHUNK_EDGE_METRES;
        beam->look[axis] = camera->forward[axis];
    }
}

/* The target from the eye. */
static void target_from_eye(float out[static 3])
{
    const PlantsTrialShot *shot = plants_trial_shot();
    for (int axis = 0; axis < 3; axis++) {
        out[axis] = (float)(shot->target[axis] - shot->eye[axis]);
    }
}

bool plants_trial_take(const Camera *camera, const MorkPlantInstance *plant, const PlantInstanceGpu *instance,
                       bool far)
{
    (void)camera;
    const PlantsTrialShot *shot = plants_trial_shot();
    if (shot == nullptr) {
        return false;
    }
    float target[3];
    target_from_eye(target);
    float off = hypotf(instance->place[0] - target[0], instance->place[2] - target[2]);
    if (shot->list && plants_trial.frames + 1 == TRIAL_FRAMES && off < 30.0f) {
        printf("trial: plant shape %u at %.3f %.3f %.3f, %.2f m off, scale %.3f yaw %.3f steep %d\n", plant->shape,
               shot->eye[0] + (double)instance->place[0], shot->eye[1] + (double)instance->place[1],
               shot->eye[2] + (double)instance->place[2], (double)off, (double)instance->style[0],
               (double)instance->place[3], plant->steep);
    }
    if (off > TRIAL_NEAR_M || plants_trial.struck.found) {
        return false;
    }
    plants_trial.struck.found = true;
    plants_trial.struck.off = off;
    plants_trial.struck.instance = *instance;
    plants_trial.struck.shape = plant->shape;
    plants_trial.struck.far = far;
    return true;
}

/* The way the blows come from in the struck plant's own frame, as an angle from +x toward +z. */
static float blows_angle(void)
{
    const PlantsTrialShot *shot = plants_trial_shot();
    const float *place = plants_trial.struck.instance.place;
    float side = shot->side * 0.01745329252f;
    float world = atan2f(-place[2], -place[0]) + side;
    /* The shader turns the plant's own x and z to world by x' = x c + z s, z' = -x s + z c. */
    float x = cosf(world), z = sinf(world);
    float c = cosf(place[3]), s = sinf(place[3]);
    return atan2f(x * s + z * c, x * c - z * s);
}

const PlantsTrialMesh *plants_trial_mesh(void)
{
    const PlantsTrialShot *shot = plants_trial_shot();
    if (shot == nullptr || plants_trial.sides == 0 || shot->stage == 0) {
        return nullptr;
    }
    constexpr float two_pi = 6.28318530717958647692f;
    float turns = blows_angle() / two_pi;
    int32_t sides = (int32_t)plants_trial.sides;
    uint32_t side = (uint32_t)(((int32_t)lroundf(turns * (float)sides) % sides + sides) % sides);
    for (uint32_t i = 0; i < plants_trial.mesh_count; i++) {
        const PlantsTrialMesh *mesh = &plants_trial.meshes[i];
        if (mesh->shape == plants_trial.struck.shape && mesh->choice == (uint32_t)shot->choice
            && mesh->stage == shot->stage && mesh->side == side) {
            return mesh;
        }
    }
    return nullptr;
}

void plants_trial_blow(const PlantMeshEntry *mesh, float at[static 3], float from[static 3])
{
    float angle = blows_angle();
    from[0] = cosf(angle);
    from[1] = 0.0f;
    from[2] = sinf(angle);
    float scale = plants_trial.struck.instance.style[0];
    bool tree = plants_shape_is_tree(plants_trial.struck.shape);
    float out = tree ? 0.16f : 0.62f * mesh->radius * scale;
    at[0] = from[0] * out;
    at[1] = tree ? PLANTS_TRUNK_WOUND_MID_M : fminf(0.62f * mesh->max_y * scale, 1.25f);
    at[2] = from[2] * out;
}

bool plants_trial_due(bool settled)
{
    if (plants_trial_shot() == nullptr) {
        return false;
    }
    if (settled) {
        plants_trial.frames++;
    }
    return plants_trial.frames >= TRIAL_FRAMES;
}

void plants_trial_next(void)
{
    plants_trial.frames = 0;
    if (++plants_trial.at >= plants_trial.count) {
        plants_trial.done = true;
    }
}
