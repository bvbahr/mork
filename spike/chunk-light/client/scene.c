#include "scene.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define PI 3.14159265f

/* Content: the sky at noon and under the moon, and the moon's sky level. */
#define MOON_LEVEL 4.0f
static const SkyLook NOON = { .light = { 1.0f, 0.98f, 0.92f }, .fog = { 0.55f, 0.70f, 0.90f } };
static const SkyLook MOON = { .light = { 0.45f, 0.60f, 1.00f }, .fog = { 0.20f, 0.28f, 0.50f } };

/* Content: the flashlight. */
#define FLASHLIGHT_LEVEL 15
#define FLASHLIGHT_RANGE 24.0f
#define FLASHLIGHT_COS_HALF 0.9f

/* The cave room's inside, from its centre on the floor, and how deep below ground it sits. */
#define ROOM_HALF 10
#define ROOM_HEIGHT 8
#define ROOM_DEPTH 40
/* The roof: its side and how far above the ground. */
#define ROOF_SIDE 48
#define ROOF_ABOVE 640

/* Where the scenes stand, from the seed's tower. */
typedef struct Landmarks {
    ClBuilding tower;
    int cx, cz;
    /* The room's floor centre, and the column the roof shades. */
    ClVoxel room;
    int roof_x, roof_z;
} Landmarks;

static const Landmarks *landmarks(void)
{
    static Landmarks l;
    static bool found;
    if (!found) {
        if (!cl_worldgen_tower(SCENE_SEED, 8, &l.tower)) {
            fprintf(stderr, "scene: no tower near the origin for this seed\n");
            exit(1);
        }
        l.cx = (l.tower.min_x + l.tower.max_x) / 2;
        l.cz = (l.tower.min_z + l.tower.max_z) / 2;
        int rx = l.tower.min_x - 40;
        l.room = (ClVoxel){ rx, cl_worldgen_surface(SCENE_SEED, rx, l.cz) - ROOM_DEPTH, l.cz };
        l.roof_x = l.tower.max_x + 70;
        l.roof_z = l.cz;
        found = true;
    }
    return &l;
}

static ClWorldPos point(float x, float y, float z)
{
    ClVoxel v = { (int)floorf(x), (int)floorf(y), (int)floorf(z) };
    ClWorldPos corner = cl_pos_translated(cl_pos_voxel_centre(v), (ClVec3){ -0.5f, -0.5f, -0.5f });
    return cl_pos_translated(corner, (ClVec3){ x - (float)v.x, y - (float)v.y, z - (float)v.z });
}

/* `to` - `from`, in voxels. */
static Vec3 between(ClWorldPos from, ClWorldPos to)
{
    ClVec3 r = cl_pos_relative_to(to, from.chunk);
    return vec3_sub((Vec3){ r.x, r.y, r.z }, (Vec3){ from.offset.x, from.offset.y, from.offset.z });
}

static Vec3 lerp3(Vec3 a, Vec3 b, float t)
{
    return vec3_add(a, vec3_scale(vec3_sub(b, a), t));
}

SkyLook sky_look(float sky_level)
{
    float t = (sky_level - MOON_LEVEL) / (15.0f - MOON_LEVEL);
    t = t < 0.0f ? 0.0f : t > 1.0f ? 1.0f : t;
    return (SkyLook){ .light = lerp3(MOON.light, NOON.light, t), .fog = lerp3(MOON.fog, NOON.fog, t) };
}

Vec3 camera_forward(const Camera *camera)
{
    return vec3_from_angles(camera->yaw, camera->pitch);
}

static Camera camera_at(ClWorldPos pos, ClWorldPos target)
{
    Vec3 d = vec3_normalize(between(pos, target));
    return (Camera){ .pos = pos, .yaw = atan2f(d.x, d.z), .pitch = asinf(d.y) };
}

static ClCone cone_along(ClWorldPos origin, Vec3 direction)
{
    Vec3 d = vec3_normalize(direction);
    return (ClCone){
        .origin = origin,
        .direction = { d.x, d.y, d.z },
        .cos_half_angle = FLASHLIGHT_COS_HALF,
        .range = FLASHLIGHT_RANGE,
        .level = FLASHLIGHT_LEVEL,
    };
}

/* Held at the right hand, a little low, along the view. */
static ClCone flashlight_in_hand(const Camera *camera)
{
    Vec3 f = camera_forward(camera);
    Vec3 right = vec3_normalize(vec3_cross(f, (Vec3){ 0, 1, 0 }));
    Vec3 up = vec3_cross(right, f);
    Vec3 hand = vec3_add(vec3_scale(right, 0.35f), vec3_scale(up, -0.3f));
    return cone_along(cl_pos_translated(camera->pos, (ClVec3){ hand.x, hand.y, hand.z }), f);
}

const char *const scene_names[] = {
    "day", "moonlit", "cave-dark", "glowstick", "flashlight", "roof-before", "roof", NULL,
};

static ClWorldPos room_point(float dx, float dy, float dz)
{
    const ClVoxel r = landmarks()->room;
    return point((float)r.x + dx, (float)r.y + dy, (float)r.z + dz);
}

bool scene_place(const char *name, Scene *scene)
{
    const Landmarks *l = landmarks();
    const ClBuilding *t = &l->tower;
    *scene = (Scene){ .sky_level = MOON_LEVEL };
    if (strcmp(name, "day") == 0 || strcmp(name, "moonlit") == 0) {
        ClWorldPos eye = point((float)l->cx - 40.5f, (float)t->base + 30.5f, (float)t->min_z - 45.5f);
        scene->camera = camera_at(eye, point((float)l->cx, (float)t->base + 12.0f, (float)l->cz));
        scene->sky_level = strcmp(name, "day") == 0 ? 15.0f : MOON_LEVEL;
    } else if (strcmp(name, "cave-dark") == 0 || strcmp(name, "glowstick") == 0) {
        scene->camera = camera_at(room_point(0.5f, 3.5f, -8.5f), room_point(0.5f, 0.5f, 0.5f));
    } else if (strcmp(name, "flashlight") == 0) {
        /* The shot looks from beside the player, so the pillar's shadow is not hidden behind it. */
        scene->camera = camera_at(room_point(-7.5f, 6.5f, -9.5f), room_point(0.5f, 2.0f, 4.0f));
        ClWorldPos hand = room_point(5.5f, 2.5f, -8.5f);
        scene->flashlight = true;
        scene->cone = cone_along(hand, between(hand, room_point(0.0f, 2.0f, 0.0f)));
    } else if (strcmp(name, "roof-before") == 0 || strcmp(name, "roof") == 0) {
        float ground = (float)cl_worldgen_surface(SCENE_SEED, l->roof_x, l->roof_z);
        ClWorldPos eye = point((float)l->roof_x + 0.5f, ground + 30.5f, (float)l->roof_z - 62.5f);
        scene->camera = camera_at(eye, point((float)l->roof_x, ground, (float)l->roof_z));
        scene->sky_level = 15.0f;
    } else {
        return false;
    }
    return true;
}

/* Sets `v` to `block` where its chunk is loaded and it is something else. */
static void put(ClWorld *world, ClVoxel v, ClBlock block)
{
    int now = cl_world_block(world, v);
    if (now >= 0 && now != (int)block) {
        cl_world_set_block(world, v, block, NULL);
    }
}

/* A sealed stone box, so no sky light reaches in, with `pillar` standing in it and `glowstick`
   on its floor. */
static void build_room(ClWorld *world, bool pillar, bool glowstick)
{
    ClVoxel r = landmarks()->room;
    for (int dy = -1; dy <= ROOM_HEIGHT; dy++) {
        for (int dz = -ROOM_HALF - 1; dz <= ROOM_HALF; dz++) {
            for (int dx = -ROOM_HALF - 1; dx <= ROOM_HALF; dx++) {
                bool shell = dy == -1 || dy == ROOM_HEIGHT || dz == -ROOM_HALF - 1 || dz == ROOM_HALF ||
                             dx == -ROOM_HALF - 1 || dx == ROOM_HALF;
                bool in_pillar = pillar && (dx == -1 || dx == 0) && (dz == -1 || dz == 0) && dy < 6;
                bool is_glowstick = glowstick && dx == 0 && dy == 0 && dz == 0;
                ClBlock block = shell || in_pillar ? ClBlock_Stone : is_glowstick ? ClBlock_Glowstick : ClBlock_Air;
                put(world, (ClVoxel){ r.x + dx, r.y + dy, r.z + dz }, block);
            }
        }
    }
}

static int chunk_of(int voxel)
{
    return voxel >= 0 ? voxel / CL_EDGE : -((-voxel + CL_EDGE - 1) / CL_EDGE);
}

/* The roof slab far above the shaded ground, its chunks loaded first: no streaming reaches up
   there, and the ground below learns of it through its column. */
static void build_roof(ClWorld *world, ClBlock block)
{
    const Landmarks *l = landmarks();
    int y = cl_world_height(world, l->roof_x, l->roof_z) + ROOF_ABOVE;
    y = y < CL_MAX_Y - 1 ? y : CL_MAX_Y - 1;
    int x0 = l->roof_x - ROOF_SIDE / 2, z0 = l->roof_z - ROOF_SIDE / 2;
    for (int cz = chunk_of(z0); cz <= chunk_of(z0 + ROOF_SIDE - 1); cz++) {
        for (int cx = chunk_of(x0); cx <= chunk_of(x0 + ROOF_SIDE - 1); cx++) {
            ClChunkPos c = { cx, chunk_of(y), cz };
            uint32_t slot;
            if (!cl_world_is_loaded(world, c)) {
                cl_world_load_chunk(world, c, &slot);
            }
        }
    }
    for (int z = z0; z < z0 + ROOF_SIDE; z++) {
        for (int x = x0; x < x0 + ROOF_SIDE; x++) {
            put(world, (ClVoxel){ x, y, z }, block);
        }
    }
}

void scene_build(const char *name, ClWorld *world)
{
    if (strcmp(name, "cave-dark") == 0) {
        build_room(world, false, false);
    } else if (strcmp(name, "glowstick") == 0) {
        build_room(world, false, true);
    } else if (strcmp(name, "flashlight") == 0) {
        build_room(world, true, false);
    } else if (strcmp(name, "roof-before") == 0) {
        build_roof(world, ClBlock_Air);
    } else if (strcmp(name, "roof") == 0) {
        build_roof(world, ClBlock_Concrete);
    }
}

/* The script's beats, in frames. */
#define ORBIT_END 300
#define DESCENT_END 600
#define DUSK_FRAMES 60
#define DIG_EVERY 6
#define GLOWSTICK_IN 660
#define GLOWSTICK_OUT 840

FlightAction flight_step(int frame, Scene *scene)
{
    const Landmarks *l = landmarks();
    const ClBuilding *t = &l->tower;
    Vec3 tower = { (float)l->cx, (float)t->base + 15.0f, (float)l->cz };
    Vec3 orbit_start = { (float)l->cx, (float)t->base + 40.0f, (float)l->cz - 80.0f };
    Vec3 door = { (float)l->cx, (float)t->base + 2.0f, (float)t->min_z };
    /* Just inside the door, over the tower's concrete ground floor, which is there to dig. */
    Vec3 dig_spot = { door.x, (float)t->base + 2.6f, door.z + 4.0f };
    *scene = (Scene){ .sky_level = 15.0f };
    FlightAction action = FLIGHT_NONE;
    if (frame < ORBIT_END) {
        float a = 2.0f * PI * (float)frame / ORBIT_END;
        Vec3 eye = { tower.x - 80.0f * sinf(a), orbit_start.y, tower.z - 80.0f * cosf(a) };
        scene->camera = camera_at(point(eye.x, eye.y, eye.z), point(tower.x, tower.y, tower.z));
    } else if (frame < DESCENT_END) {
        float s = (float)(frame - ORBIT_END) / (DESCENT_END - ORBIT_END);
        float dusk = (float)(frame - ORBIT_END) / DUSK_FRAMES;
        scene->sky_level = 15.0f - (15.0f - MOON_LEVEL) * (dusk < 1.0f ? dusk : 1.0f);
        Vec3 eye = lerp3(orbit_start, dig_spot, s);
        scene->camera = camera_at(point(eye.x, eye.y, eye.z), point(door.x, door.y, door.z + 12.0f));
    } else {
        int f = frame - DESCENT_END;
        scene->sky_level = MOON_LEVEL;
        scene->camera = (Camera){
            .pos = point(dig_spot.x, dig_spot.y, dig_spot.z),
            /* Swept fast enough that each dig reaches a fresh column of floor. */
            .yaw = 0.8f * sinf((float)f * 0.03f),
            .pitch = -0.7f,
        };
        if (frame == GLOWSTICK_IN) {
            action = FLIGHT_PLACE_GLOWSTICK;
        } else if (frame == GLOWSTICK_OUT) {
            action = FLIGHT_REMOVE_GLOWSTICK;
        } else if (f % DIG_EVERY == 0) {
            action = FLIGHT_DIG;
        }
    }
    scene->flashlight = frame >= ORBIT_END;
    if (scene->flashlight) {
        scene->cone = flashlight_in_hand(&scene->camera);
    }
    return action;
}
