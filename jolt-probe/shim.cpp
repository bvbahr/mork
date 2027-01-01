// Jolt behind shim.h's functions. One world is used by one thread.
#include <Jolt/Jolt.h>

#include <Jolt/ConfigurationString.h>

#include <Jolt/Core/Factory.h>
#include <Jolt/Core/JobSystemSingleThreaded.h>
#include <Jolt/Core/TempAllocator.h>
#include <Jolt/Physics/Body/BodyCreationSettings.h>
#include <Jolt/Physics/Collision/CastResult.h>
#include <Jolt/Physics/Collision/ContactListener.h>
#include <Jolt/Physics/Collision/RayCast.h>
#include <Jolt/Physics/Collision/Shape/BoxShape.h>
#include <Jolt/Physics/Collision/Shape/CylinderShape.h>
#include <Jolt/Physics/Collision/Shape/MeshShape.h>
#include <Jolt/Physics/Collision/Shape/MutableCompoundShape.h>
#include <Jolt/Physics/PhysicsSystem.h>
#include <Jolt/RegisterTypes.h>

#include <algorithm>
#include <array>
#include <mutex>
#include <string>
#include <stdio.h>
#include <stdlib.h>
#include <utility>
#include <vector>

#include "shim.h"

extern "C" {
void* jw_allocate(size_t size);
void* jw_aligned_allocate(size_t size, size_t alignment);
void* jw_reallocate(void* block, size_t old_size, size_t size);
void jw_free(void* block);
}

using namespace JPH;

namespace {

constexpr ObjectLayer kStill = 0;
constexpr ObjectLayer kMoving = 1;

class Layers final : public BroadPhaseLayerInterface {
public:
    uint GetNumBroadPhaseLayers() const override { return 2; }
    BroadPhaseLayer GetBroadPhaseLayer(ObjectLayer layer) const override { return BroadPhaseLayer(uint8(layer)); }
#if defined(JPH_EXTERNAL_PROFILE) || defined(JPH_PROFILE_ENABLED)
    const char* GetBroadPhaseLayerName(BroadPhaseLayer) const override { return "layer"; }
#endif
};

class VersusBroad final : public ObjectVsBroadPhaseLayerFilter {
public:
    bool ShouldCollide(ObjectLayer layer, BroadPhaseLayer other) const override {
        return layer == kMoving || other == BroadPhaseLayer(uint8(kMoving));
    }
};

class Versus final : public ObjectLayerPairFilter {
public:
    bool ShouldCollide(ObjectLayer a, ObjectLayer b) const override { return a == kMoving || b == kMoving; }
};

class StillBroad final : public BroadPhaseLayerFilter {
public:
    bool ShouldCollide(BroadPhaseLayer layer) const override { return layer == BroadPhaseLayer(uint8(kStill)); }
};

class StillLayer final : public ObjectLayerFilter {
public:
    bool ShouldCollide(ObjectLayer layer) const override { return layer == kStill; }
};

// Jolt's own stack allocator, with how full it got.
class Temp final : public TempAllocator {
public:
    JPH_OVERRIDE_NEW_DELETE
    explicit Temp(uint size) : inner(size) {}
    void* Allocate(uint size) override {
        void* out = inner.Allocate(size);
        peak = std::max(peak, uint32(inner.GetUsage()));
        return out;
    }
    void Free(void* at, uint size) override { inner.Free(at, size); }
    TempAllocatorImpl inner;
    uint32 peak = 0;
};

class Listener final : public ContactListener {
public:
    void OnContactAdded(const Body& a, const Body& b, const ContactManifold& m, ContactSettings&) override {
        keep(a, b, m);
    }
    void OnContactPersisted(const Body& a, const Body& b, const ContactManifold& m, ContactSettings&) override {
        keep(a, b, m);
    }
    void keep(const Body& a, const Body& b, const ContactManifold& m) {
        if (normals) {
            // From the first body to the second, so turned where the first is the one that moves.
            Vec3 n = a.IsDynamic() ? -m.mWorldSpaceNormal : m.mWorldSpaceNormal;
            touches.push_back({double(n.GetX()), double(n.GetY()), double(n.GetZ()), double(m.mPenetrationDepth)});
        }
        if (pairs.size() == pairs.capacity()) {
            fputs("jolt-probe: void: the probe's own contact list is full\n", stderr);
            abort();
        }
        pairs.emplace_back(a.GetUserData(), b.GetUserData());
    }
    std::vector<std::pair<uint64_t, uint64_t>> pairs;
    std::vector<std::array<double, 4>> touches;
    bool normals = false;
};

void start() {
    static std::once_flag once;
    std::call_once(once, [] {
        JPH::Allocate = jw_allocate;
        JPH::Reallocate = jw_reallocate;
        JPH::Free = jw_free;
        JPH::AlignedAllocate = jw_aligned_allocate;
        JPH::AlignedFree = jw_free;
        Factory::sInstance = new Factory();
        RegisterTypes();
    });
}

RVec3 place_of(const double* v) { return RVec3(Real(v[0]), Real(v[1]), Real(v[2])); }
Vec3 way_of(const double* v) { return Vec3(float(v[0]), float(v[1]), float(v[2])); }
Quat turn_of(const double* q) { return Quat(float(q[0]), float(q[1]), float(q[2]), float(q[3])).Normalized(); }

template <class V>
void tell(const V& v, double* out) {
    out[0] = double(v.GetX());
    out[1] = double(v.GetY());
    out[2] = double(v.GetZ());
}

ShapeRefC shape_of(const ShapeSettings& settings) {
    ShapeSettings::ShapeResult made = settings.Create();
    if (made.HasError()) {
        fprintf(stderr, "jolt-probe: a shape: %s\n", made.GetError().c_str());
        abort();
    }
    return made.Get();
}

ShapeRefC mesh_shape(const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles) {
    VertexList vertices;
    vertices.reserve(n_points);
    for (uint32_t i = 0; i < n_points; ++i)
        vertices.push_back(Float3(float(points[3 * i]), float(points[3 * i + 1]), float(points[3 * i + 2])));
    IndexedTriangleList triangles;
    triangles.reserve(n_triangles);
    for (uint32_t i = 0; i < n_triangles; ++i)
        triangles.push_back(IndexedTriangle(indices[3 * i], indices[3 * i + 1], indices[3 * i + 2], 0));
    MeshShapeSettings settings(std::move(vertices), std::move(triangles));
    settings.SetEmbedded();
    return shape_of(settings);
}

}  // namespace

namespace {

// What the last step's moves were: by body, and which bodies were moved.
struct Record {
    explicit Record(uint32_t bodies) : of(bodies) { ids.reserve(bodies); }
    std::vector<JwMoved> of;
    std::vector<BodyID> ids;
};

// The record of the world that is stepping on this thread: the job system runs every job on the caller's.
thread_local Record* recording = nullptr;

}  // namespace

// The two calls of the patched PhysicsSystem.cpp. They only read the engine's own.
namespace JPH {

void JwRecordSpeed(const Body& body) {
    if (recording == nullptr) return;
    JwMoved& moved = recording->of[body.GetID().GetIndex()];
    tell(body.GetLinearVelocity(), moved.by);
    moved.moved = 1;
    recording->ids.push_back(body.GetID());
}

void JwRecordPoses(const PhysicsSystem& system) {
    if (recording == nullptr) return;
    for (BodyID id : recording->ids) {
        const Body* body = system.GetBodyLockInterfaceNoLock().TryGetBody(id);
        if (body == nullptr) abort();
        JwMoved& moved = recording->of[id.GetIndex()];
        tell(body->GetPosition(), moved.at);
        const Quat turn = body->GetRotation();
        moved.turn[0] = turn.GetX();
        moved.turn[1] = turn.GetY();
        moved.turn[2] = turn.GetZ();
        moved.turn[3] = turn.GetW();
    }
}

}  // namespace JPH

struct JwShape {
    JPH_OVERRIDE_NEW_DELETE
    ShapeRefC shape;
};

struct JwWorld {
    JPH_OVERRIDE_NEW_DELETE
    explicit JwWorld(const JwConfig& config) : temp(config.temp_bytes), jobs(cMaxPhysicsJobs), record(config.max_bodies) {}
    Layers layers;
    VersusBroad versus_broad;
    Versus versus;
    Temp temp;
    JobSystemSingleThreaded jobs;
    PhysicsSystem system;
    Listener listener;
    bool listens = false;
    // The ground as one body, where its meshes are parts.
    Ref<MutableCompoundShape> ground;
    BodyID ground_body;
    std::vector<Vec3> part_at;
    ShapeRefC prepared;
    Record record;
};

namespace {

BodyInterface& bodies_of(JwWorld* world) { return world->system.GetBodyInterfaceNoLock(); }

const Body& held(const JwWorld* world, uint32_t id) {
    const Body* body = world->system.GetBodyLockInterfaceNoLock().TryGetBody(BodyID(id));
    if (body == nullptr) abort();
    return *body;
}

uint32_t add(JwWorld* world, const BodyCreationSettings& settings, EActivation activation) {
    BodyID id = bodies_of(world).CreateAndAddBody(settings, activation);
    if (id.IsInvalid()) {
        fputs("jolt-probe: void: no room for another body\n", stderr);
        abort();
    }
    return id.GetIndexAndSequenceNumber();
}

JwWorld* make(const JwConfig* config) {
    start();
    JwWorld* world = new JwWorld(*config);
    world->system.Init(config->max_bodies, 0, config->max_pairs, config->max_contacts, world->layers,
                       world->versus_broad, world->versus);
    PhysicsSettings settings = world->system.GetPhysicsSettings();
    if (config->slop >= 0.0f) settings.mPenetrationSlop = config->slop;
    if (config->cast_threshold >= 0.0f) settings.mLinearCastThreshold = config->cast_threshold;
    if (config->sleep_velocity >= 0.0f) settings.mPointVelocitySleepThreshold = config->sleep_velocity;
    world->system.SetPhysicsSettings(settings);
    world->system.SetGravity(Vec3(0.0f, float(config->gravity), 0.0f));
    world->listens = config->listen != 0;
    if (world->listens) {
        world->listener.pairs.reserve(1 << 16);
        world->listener.normals = config->listen == 2;
        world->system.SetContactListener(&world->listener);
    }
    return world;
}

void destroy(JwWorld* world) {
    // The bodies go with the system.
    delete world;
}

uint32_t mesh(JwWorld* world, const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles,
              const double* at, double friction) {
    BodyCreationSettings settings(mesh_shape(points, n_points, indices, n_triangles), place_of(at), Quat::sIdentity(),
                                  EMotionType::Static, kStill);
    settings.mFriction = float(friction);
    settings.mRestitution = 0.0f;
    return add(world, settings, EActivation::DontActivate);
}

// Jolt leaves it to its user to wake what lies by a static body that changes.
void wake_at(JwWorld* world, const AABox& bounds) {
    AABox grown = bounds;
    grown.ExpandBy(Vec3::sReplicate(0.1f));
    bodies_of(world).ActivateBodiesInAABox(grown, BroadPhaseLayerFilter(), ObjectLayerFilter());
}

void reshape(JwWorld* world, uint32_t id, const double* points, uint32_t n_points, const uint32_t* indices,
             uint32_t n_triangles) {
    AABox before = held(world, id).GetWorldSpaceBounds();
    bodies_of(world).SetShape(BodyID(id), mesh_shape(points, n_points, indices, n_triangles), false,
                              EActivation::DontActivate);
    wake_at(world, before);
    wake_at(world, held(world, id).GetWorldSpaceBounds());
}

void remove(JwWorld* world, uint32_t id) {
    AABox before = held(world, id).GetWorldSpaceBounds();
    bodies_of(world).RemoveBody(BodyID(id));
    bodies_of(world).DestroyBody(BodyID(id));
    wake_at(world, before);
}

AABox part_bounds(const JwWorld* world, uint32_t index) {
    AABox bounds = world->ground->GetSubShape(index).mShape->GetLocalBounds();
    bounds.Translate(world->part_at[index]);
    return bounds;
}

// A compound of meshes has no mass, so its centre stays at its origin, where the body is.
void changed(JwWorld* world) {
    if (world->ground->GetCenterOfMass() != Vec3::sZero()) abort();
    bodies_of(world).NotifyShapeChanged(world->ground_body, Vec3::sZero(), false, EActivation::DontActivate);
}

void add_part(JwWorld* world, const ShapeRefC& shape, const double* at, double friction) {
    Vec3 where = way_of(at);
    world->part_at.push_back(where);
    if (world->ground == nullptr) {
        MutableCompoundShapeSettings settings;
        settings.SetEmbedded();
        settings.AddShape(where, Quat::sIdentity(), shape);
        ShapeSettings::ShapeResult made = settings.Create();
        if (made.HasError()) abort();
        world->ground = static_cast<MutableCompoundShape*>(made.Get().GetPtr());
        BodyCreationSettings body(world->ground, RVec3::sZero(), Quat::sIdentity(), EMotionType::Static, kStill);
        body.mFriction = float(friction);
        body.mRestitution = 0.0f;
        world->ground_body = BodyID(add(world, body, EActivation::DontActivate));
    } else {
        world->ground->AddShape(where, Quat::sIdentity(), shape);
        changed(world);
    }
    wake_at(world, part_bounds(world, uint32_t(world->part_at.size() - 1)));
}

void part(JwWorld* world, const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles,
          const double* at, double friction) {
    add_part(world, mesh_shape(points, n_points, indices, n_triangles), at, friction);
}

JwShape* shape(const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles) {
    start();
    JwShape* out = new JwShape;
    out->shape = mesh_shape(points, n_points, indices, n_triangles);
    return out;
}

void free_shape(JwShape* shape) { delete shape; }

void part_shape(JwWorld* world, const JwShape* shape, const double* at, double friction) {
    add_part(world, shape->shape, at, friction);
}

// The ground of another world as this one's: the same shape, which neither may change from now on.
void share_ground(JwWorld* world, const JwWorld* from, double friction) {
    if (from->ground == nullptr || world->ground != nullptr) abort();
    world->ground = from->ground;
    BodyCreationSettings body(world->ground, RVec3::sZero(), Quat::sIdentity(), EMotionType::Static, kStill);
    body.mFriction = float(friction);
    body.mRestitution = 0.0f;
    world->ground_body = BodyID(add(world, body, EActivation::DontActivate));
}

void prepare(JwWorld* world, const double* points, uint32_t n_points, const uint32_t* indices, uint32_t n_triangles) {
    world->prepared = mesh_shape(points, n_points, indices, n_triangles);
}

void swap_part(JwWorld* world, uint32_t index) {
    AABox before = part_bounds(world, index);
    world->ground->ModifyShape(index, world->part_at[index], Quat::sIdentity(), world->prepared);
    world->prepared = nullptr;
    changed(world);
    wake_at(world, before);
    wake_at(world, part_bounds(world, index));
}

void swap_shape(JwWorld* world, uint32_t index, const JwShape* shape) {
    world->prepared = shape->shape;
    swap_part(world, index);
}

uint32_t parts(const JwWorld* world) { return world->ground == nullptr ? 0 : world->ground->GetNumSubShapes(); }

int32_t part_where(const JwWorld* world, uint32_t index, const JwShape* shape, double* at) {
    if (index >= parts(world)) abort();
    const CompoundShape::SubShape& part = world->ground->GetSubShape(index);
    // A mesh has no centre of mass of its own, and the compound's is its origin.
    tell(part.GetPositionCOM(), at);
    return part.mShape.GetPtr() == shape->shape.GetPtr() ? 1 : 0;
}

void remove_part(JwWorld* world, uint32_t index) {
    AABox before = part_bounds(world, index);
    world->ground->RemoveShape(index);
    world->part_at.erase(world->part_at.begin() + index);
    changed(world);
    wake_at(world, before);
}

uint32_t trunk(JwWorld* world, const double* centre, double half, double radius, double friction) {
    BodyCreationSettings settings(new CylinderShape(float(half), float(radius)), place_of(centre), Quat::sIdentity(),
                                  EMotionType::Static, kStill);
    settings.mFriction = float(friction);
    settings.mRestitution = 0.0f;
    return add(world, settings, EActivation::DontActivate);
}

BodyCreationSettings settings_of(const JwBody* told, Quat turn) {
    ShapeRefC shape;
    float round = told->convex_radius < 0.0f ? cDefaultConvexRadius : told->convex_radius;
    if (told->kind == 1)
        shape = new CylinderShape(float(told->half[1]), float(told->half[0]), round);
    else
        shape = new BoxShape(way_of(told->half), round);
    BodyCreationSettings settings(shape, place_of(told->at), turn, EMotionType::Dynamic, kMoving);
    settings.mMotionQuality = EMotionQuality::LinearCast;
    settings.mEnhancedInternalEdgeRemoval = true;
    // Kind 2 is a box whose hull is left out: it meets nothing, and only what is put on it by force holds it.
    if (told->kind == 2) {
        settings.mIsSensor = true;
        settings.mMotionQuality = EMotionQuality::Discrete;
    }
    settings.mFriction = float(told->friction);
    settings.mRestitution = 0.0f;
    settings.mOverrideMassProperties = EOverrideMassProperties::CalculateInertia;
    settings.mMassPropertiesOverride.mMass = float(told->mass);
    settings.mUserData = told->user;
    settings.mLinearDamping = told->linear_damping;
    settings.mAngularDamping = told->angular_damping;
    if (told->max_spin > 0.0f) settings.mMaxAngularVelocity = told->max_spin;
    return settings;
}

uint32_t body(JwWorld* world, const JwBody* told) {
    return add(world, settings_of(told, turn_of(told->turn)), EActivation::Activate);
}

uint32_t restore(JwWorld* world, const JwBody* told, const JwState* state) {
    JwBody there = *told;
    std::copy(state->at, state->at + 3, there.at);
    // Not normalized again: the engine's own turn, to the last bit.
    const double* q = state->turn;
    BodyCreationSettings settings =
        settings_of(&there, Quat(float(q[0]), float(q[1]), float(q[2]), float(q[3])));
    settings.mLinearVelocity = way_of(state->velocity);
    settings.mAngularVelocity = way_of(state->spin);
    return add(world, settings, state->asleep != 0 ? EActivation::DontActivate : EActivation::Activate);
}

void velocity(JwWorld* world, uint32_t id, const double* linear, const double* angular) {
    bodies_of(world).ActivateBody(BodyID(id));
    bodies_of(world).SetLinearAndAngularVelocity(BodyID(id), way_of(linear), way_of(angular));
}

void place(JwWorld* world, uint32_t id, const double* at, const double* turn, const double* linear) {
    BodyInterface& bodies = bodies_of(world);
    bodies.SetPositionAndRotation(BodyID(id), place_of(at), turn_of(turn), EActivation::Activate);
    bodies.SetLinearAndAngularVelocity(BodyID(id), way_of(linear), Vec3::sZero());
    Body* body = world->system.GetBodyLockInterfaceNoLock().TryGetBody(BodyID(id));
    body->ResetForce();
    body->ResetTorque();
}

void activate(JwWorld* world, uint32_t id) { bodies_of(world).ActivateBody(BodyID(id)); }

void state(const JwWorld* world, uint32_t id, JwState* out) {
    const Body& body = held(world, id);
    tell(body.GetPosition(), out->at);
    Quat turn = body.GetRotation();
    out->turn[0] = turn.GetX();
    out->turn[1] = turn.GetY();
    out->turn[2] = turn.GetZ();
    out->turn[3] = turn.GetW();
    tell(body.GetLinearVelocity(), out->velocity);
    tell(body.GetAngularVelocity(), out->spin);
    out->asleep = body.IsActive() ? 0 : 1;
}

void point_velocity(const JwWorld* world, uint32_t id, const double* point, double* out) {
    tell(held(world, id).GetPointVelocity(place_of(point)), out);
}

void force(JwWorld* world, uint32_t id, const double* force, const double* point, int32_t wake) {
    bodies_of(world).AddForce(BodyID(id), way_of(force), place_of(point),
                              wake != 0 ? EActivation::Activate : EActivation::DontActivate);
}

int32_t ray(const JwWorld* world, const double* from, const double* way, double* share, double* normal) {
    RRayCast cast(place_of(from), way_of(way));
    RayCastResult hit;
    StillBroad broad;
    StillLayer layer;
    if (!world->system.GetNarrowPhaseQueryNoLock().CastRay(cast, hit, broad, layer)) return 0;
    *share = hit.mFraction;
    tell(held(world, hit.mBodyID.GetIndexAndSequenceNumber())
             .GetWorldSpaceSurfaceNormal(hit.mSubShapeID2, cast.GetPointOnRay(hit.mFraction)),
         normal);
    return 1;
}

void optimize(JwWorld* world) { world->system.OptimizeBroadPhase(); }

uint32_t step(JwWorld* world, float dt) {
    world->listener.pairs.clear();
    world->listener.touches.clear();
    for (BodyID id : world->record.ids) world->record.of[id.GetIndex()] = JwMoved{};
    world->record.ids.clear();
    recording = &world->record;
    const auto errors = world->system.Update(dt, 1, &world->temp, &world->jobs);
    recording = nullptr;
    return uint32_t(errors);
}

void moved(const JwWorld* world, uint32_t id, JwMoved* out) { *out = world->record.of[BodyID(id).GetIndex()]; }

uint32_t contacts(JwWorld* world, uint64_t* pairs, uint32_t capacity) {
    auto& kept = world->listener.pairs;
    for (auto& pair : kept)
        if (pair.first > pair.second) std::swap(pair.first, pair.second);
    std::sort(kept.begin(), kept.end());
    kept.erase(std::unique(kept.begin(), kept.end()), kept.end());
    if (kept.size() > capacity) abort();
    for (size_t i = 0; i < kept.size(); ++i) {
        pairs[2 * i] = kept[i].first;
        pairs[2 * i + 1] = kept[i].second;
    }
    return uint32_t(kept.size());
}

uint32_t temp_peak(const JwWorld* world) { return world->temp.peak; }

uint32_t touching(const JwWorld* world, double* out, uint32_t capacity) {
    const auto& touches = world->listener.touches;
    uint32_t n = std::min(uint32_t(touches.size()), capacity);
    for (uint32_t i = 0; i < n; ++i)
        std::copy(touches[i].begin(), touches[i].end(), out + 4 * i);
    return n;
}

const JwApi kApi = {make,      destroy,     mesh,     reshape,  remove,         part,     prepare,   swap_part,
                    remove_part, trunk,     body,     velocity, place,          activate, state,     point_velocity,
                    force,     ray,         optimize, step,     contacts,       temp_peak, touching,  share_ground, moved,
                    restore,   shape,       free_shape, part_shape, swap_shape, parts,    part_where};

}  // namespace

#ifdef JW_DOUBLE
extern "C" const JwApi* jwd_api(void) { return &kApi; }
#else
extern "C" const JwApi* jw_api(void) { return &kApi; }
// The level asked of the build, and what Jolt's own macros say it was built with.
extern "C" const char* jw_built(void) {
    static const std::string built = std::string("level " MORK_JOLT_LEVEL ": ") + GetConfigurationString();
    return built.c_str();
}
#endif
