// The plain C face of Jolt for the strike and load probes (task/engine-choice), thrown away with them.
// build.rs compiles it twice, once with each of Jolt's two precisions of places; `JW_DOUBLE` names the second.
#pragma once

#include <stddef.h>
#include <stdint.h>

typedef struct JwWorld JwWorld;
// A mesh's shape that stands apart from any world, so that any thread may build one.
typedef struct JwShape JwShape;

typedef struct {
    double gravity;
    uint32_t max_bodies;
    uint32_t max_pairs;
    uint32_t max_contacts;
    uint32_t temp_bytes;
    // Jolt's own where negative.
    float slop;
    float cast_threshold;
    float sleep_velocity;
    // 1: the pairs of each step's contacts are kept, for `contacts`; 2: their normals and depths too, for `touching`.
    int32_t listen;
} JwConfig;

typedef struct {
    // 0 a box of half sides `half`, 1 an upright cylinder of radius half[0] and half height half[1].
    int32_t kind;
    double half[3];
    double at[3];
    double turn[4];
    double mass;
    double friction;
    uint64_t user;
    float linear_damping;
    float angular_damping;
    // Jolt's own where not positive.
    float max_spin;
    // The rounding of the shape's edges, m; Jolt's own where negative.
    float convex_radius;
} JwBody;

typedef struct {
    double at[3];
    double turn[4];
    double velocity[3];
    double spin[3];
    int32_t asleep;
} JwState;

// How one step moved a body, as the patched Jolt tells it (patches/moved.patch).
typedef struct {
    // The speed it was moved by.
    double by[3];
    // Its pose after the move and the sweeps, before the first pass that pushes bodies apart.
    double at[3];
    double turn[4];
    // 0 where the step did not move it, as it slept: the rest then says nothing.
    int32_t moved;
} JwMoved;

// Every function of one precision's build.
typedef struct {
    JwWorld* (*make)(const JwConfig*);
    void (*destroy)(JwWorld*);
    uint32_t (*mesh)(JwWorld*, const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles,
                     const double* at, double friction);
    void (*reshape)(JwWorld*, uint32_t id, const double* points, uint32_t n_points, const uint32_t* indices,
                    uint32_t n_triangles);
    void (*remove)(JwWorld*, uint32_t id);
    // The ground as one static body whose compound shape has a part for each mesh, in the order they came.
    void (*part)(JwWorld*, const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles,
                 const double* at, double friction);
    // A mesh's shape, built and kept for the next `swap_part`.
    void (*prepare)(JwWorld*, const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles);
    // The prepared shape takes the place of part `index`, which wakes what lies by the old one and by the new.
    void (*swap_part)(JwWorld*, uint32_t index);
    void (*remove_part)(JwWorld*, uint32_t index);
    uint32_t (*trunk)(JwWorld*, const double* centre, double half, double radius, double friction);
    uint32_t (*body)(JwWorld*, const JwBody*);
    void (*velocity)(JwWorld*, uint32_t id, const double* linear, const double* angular);
    void (*place)(JwWorld*, uint32_t id, const double* at, const double* turn, const double* linear);
    void (*activate)(JwWorld*, uint32_t id);
    void (*state)(const JwWorld*, uint32_t id, JwState*);
    void (*point_velocity)(const JwWorld*, uint32_t id, const double* point, double* out);
    void (*force)(JwWorld*, uint32_t id, const double* force, const double* point, int32_t wake);
    // The nearest static body along from + way: the share of `way` and the surface's normal.
    int32_t (*ray)(const JwWorld*, const double* from, const double* way, double* share, double* normal);
    void (*optimize)(JwWorld*);
    // Jolt's EPhysicsUpdateError bits.
    uint32_t (*step)(JwWorld*, float dt);
    // The pairs of bodies of the last step's contacts, by their `user` (the ground's is 0), each once.
    uint32_t (*contacts)(JwWorld*, uint64_t* pairs, uint32_t capacity);
    uint32_t (*temp_peak)(const JwWorld*);
    // Four numbers a contact of the last step: the normal that pushes the moving body, and the depth.
    uint32_t (*touching)(const JwWorld*, double* out, uint32_t capacity);
    // The ground of `from` as `world`'s, the shape shared.
    void (*share_ground)(JwWorld* world, const JwWorld* from, double friction);
    void (*moved)(const JwWorld*, uint32_t id, JwMoved* out);
    // A body as a save told it: at that place and turn to the last bit, with those speeds, and asleep if it was.
    uint32_t (*restore)(JwWorld*, const JwBody*, const JwState*);
    JwShape* (*shape)(const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles);
    void (*free_shape)(JwShape*);
    // `part` and `swap_part` with a shape built before, which the world holds on to as long as it needs it.
    void (*part_shape)(JwWorld*, const JwShape*, const double* at, double friction);
    void (*swap_shape)(JwWorld*, uint32_t index, const JwShape*);
    // How many parts the ground has, and where part `index` is, as the compound itself says; 1 where it is `shape`.
    uint32_t (*parts)(const JwWorld*);
    int32_t (*part_where)(const JwWorld*, uint32_t index, const JwShape* shape, double* at);
} JwApi;

#ifdef __cplusplus
extern "C" {
#endif

const JwApi* jw_api(void);
const JwApi* jwd_api(void);
// What Jolt's allocator hooks have seen on the calling thread: bytes asked for ever, and bytes held now.
const char* jw_built(void);
uint64_t jw_asked(void);
int64_t jw_live(void);

#ifdef __cplusplus
}
#endif
