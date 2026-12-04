#include "director.h"

#include <math.h>

static const float pi = 3.14159265358979f;
static const float fov_y = 0.95f; // radians, about 55 degrees

const Shot director_shots[] = {
    {"crowd-above", 6.0, VIEW_ABOVE, 0},
    {"closeup", 9.0, VIEW_CLOSEUP, 0},
    // Within the head's reach on either side, then past it, where the head stops at its limit.
    {"head-left", 11.0, VIEW_HEAD, 30},
    {"head-right", 13.0, VIEW_HEAD, -30},
    {"head-beyond", 15.0, VIEW_HEAD, 80},
};
const int director_shot_count = sizeof director_shots / sizeof director_shots[0];

static ActorsPosition moved(ActorsPosition from, float x, float y, float z) {
    const float delta[3] = {x, y, z};
    ActorsPosition out;
    actors_position_moved(&from, delta, &out);
    return out;
}

static Camera looking(ActorsPosition eye, ActorsPosition target) {
    Camera camera = {.eye = eye, .fov_y = fov_y};
    actors_position_between(&eye, &target, camera.forward);
    float length = sqrtf(camera.forward[0] * camera.forward[0] + camera.forward[1] * camera.forward[1] +
                         camera.forward[2] * camera.forward[2]);
    for (int axis = 0; axis < 3; axis++) camera.forward[axis] /= length;
    return camera;
}

// The first actor that both walks and attacks, so the close-up has one in it.
static int walking_attacker(const Crowd *crowd) {
    for (int i = 0; i < crowd->count; i++) {
        if (crowd->actors[i].speed > 0 && crowd->actors[i].attack_every > 0) return i;
    }
    return 0;
}

Camera director_camera(const Crowd *crowd, View view, float bearing_degrees, double time) {
    float half = crowd->side * 0.5f;
    ActorsPosition centre = moved(crowd->origin, half, 0, half);
    switch (view) {
    case VIEW_ORBIT: {
        float angle = (float)(time * 2 * pi / 40.0);
        float reach = crowd->side * 1.15f;
        return looking(moved(centre, reach * sinf(angle), crowd->side * 0.7f, -reach * cosf(angle)), centre);
    }
    case VIEW_ABOVE:
        return looking(moved(centre, 0, crowd->side * 0.8f, -crowd->side * 0.55f), moved(centre, 0, 0, crowd->side * 0.1f));
    case VIEW_CLOSEUP: {
        ActorsPosition at = crowd->actors[walking_attacker(crowd)].spawned_at;
        return looking(moved(at, 2.0f, 2.2f, -7.5f), moved(at, 0, 0.9f, 1.0f));
    }
    case VIEW_HEAD: {
        // A shambler: its face reads best, and its head is at a person's eye height.
        const CrowdActor *actor = &crowd->actors[crowd_first_standing(crowd, 0)];
        float bearing = actor->heading0 + bearing_degrees * pi / 180.0f;
        // Near enough that walkers seldom pass between.
        const float distance = 2.0f;
        ActorsPosition eye = moved(actor->spawned_at, distance * sinf(bearing), 1.5f, distance * cosf(bearing));
        return looking(eye, moved(actor->spawned_at, 0, 1.2f, 0));
    }
    }
    return looking(moved(centre, 0, 10, -10), centre);
}
