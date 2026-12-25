/* The trees and rocks of the map trial (task/woods-and-rocks, never merged), part of look.c: the plants of
   the columns of chunks around the eye, asked from the core as the eye moves, drawn by one instanced draw for
   each kind and form, lit, hazed and shadowed as the study's figures and casting nothing. The models are
   MORK_LOOK_PLANTS (look/plants.mjs writes them). MORK_LOOK_WOOD=study-pines draws the study's own pines.
   MORK_LOOK_FEET prints, with each build of the ground, how far the feet are from the drawn ground. */

enum { PLANT_KINDS = 16, PLANT_FORMS = 4, PLANT_PINES = 3 };
/* On a slope a tree's crown is lifted until its lowest boughs stand this high over the ground uphill of it, its
   trunk drawn out from LIFT_FROM up. Metres. */
constexpr float CROWN_CLEAR = 2.2f;
constexpr float LIFT_FROM = 0.4f;
enum { PLANT_FULL, PLANT_FAR, PLANT_STUDY, PLANT_STUDY_FAR };
/* The columns kept, by their place modulo this: more than the view is wide. */
constexpr int PLANT_SIDE = 64;
constexpr int PLANTS_MOST = 16384;
/* Where the full form gives way to the far one, and back, metres. */
constexpr float FAR_BEYOND = 26;
constexpr float FULL_WITHIN = 22;

typedef struct PlantColumn {
    int x, z;
    bool filled;
    uint32_t count;
    MorkLookPlant plants[4];
    bool far[4];
} PlantColumn;

typedef struct PlantAt {
    float place[4];
    float size;
    /* How far the crown is raised, metres, and the mesh's height from which all of it is. */
    float lift, crown;
} PlantAt;

static struct {
    bool on, study_pines, feet, stale;
    sg_pipeline pipeline;
    sg_buffer vertices, instances;
    struct { int first, count; float crown; } meshes[PLANT_KINDS][PLANT_FORMS];
    /* How far each kind's boughs go from its trunk, voxels, or 0 for a kind that lifts none. */
    float reach[PLANT_KINDS];
    struct { int first, count; } drawn[PLANT_KINDS][PLANT_FORMS];
    PlantColumn *columns;
    PlantAt *kept, *sorted;
    uint8_t *of;
    float radius;
    /* The eye, in voxels of the world. */
    double eye[2];
    int total, triangles, draws, most_triangles;
} plants = { .radius = 184 };

static const char *const PLANT_VS =
    "uniform mat4 view_proj;\n"
    "layout(location = 0) in vec3 position;\n"
    "layout(location = 1) in vec3 normal;\n"
    "layout(location = 2) in vec4 colour;\n"
    "layout(location = 3) in vec4 place;\n"
    "layout(location = 4) in vec3 size_lift;\n"
    "SPAN out vec3 v_seen;\n"
    "SPAN out vec3 v_normal;\n"
    "SPAN out vec4 v_colour;\n"
    "out vec3 v_middle;\n"
    "SPAN out vec3 v_rest;\n"
    "flat out float v_sky;\n"
    "void main() {\n"
    "  float c = cos(place.w), s = sin(place.w);\n"
    "  mat3 yaw = mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);\n"
    "  v_seen = yaw * (position * size_lift.x) + place.xyz;\n"
    "  if (size_lift.y > 0.0) v_seen.y += size_lift.y * clamp((position.y - 0.4) / (size_lift.z - 0.4), 0.0, 1.0);\n"
    "  v_middle = v_seen;\n"
    "  v_normal = yaw * normal;\n"
    "  v_colour = colour;\n"
    "  v_rest = position;\n"
    "  v_sky = 15.0;\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n";

static bool plants_pipeline(bool facets)
{
    if (!plants.on) {
        return true;
    }
    static char fragment[SOURCE_BYTES], vertex[SOURCE_BYTES];
    const char *vs = SOURCE(vertex, look_glsl_version(), PLANT_VS);
    const char *fs = facets ? SOURCE(fragment, look_glsl_version(), SKY_GLSL, FACETS_FS, look_glsl(FIGURE_FRAG))
                            : SOURCE(fragment, look_glsl_version(), SKY_GLSL, LOOK_FS_GLSL, FIGURE_FS);
    if (vs == nullptr || fs == nullptr) {
        return false;
    }
    sg_shader_desc shader = {
        .vertex_func.source = vs,
        .fragment_func.source = fs,
        .attrs = {
            [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },
            [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "normal" },
            [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "colour" },
            [3] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "place" },
            [4] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "size_lift" },
        },
        .uniform_blocks = {
            [0] = { .stage = SG_SHADERSTAGE_VERTEX, .size = 16 * sizeof(float),
                    .glsl_uniforms[0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" } },
            [1] = SKY_BLOCK,
            [2] = SURROUNDINGS_BLOCK,
            [3] = LOOK_BLOCK(SG_SHADERSTAGE_FRAGMENT),
        },
        .views = {
            [0] = SURFACE_VIEW,
            [1] = GROUND_VIEW(SG_SHADERSTAGE_FRAGMENT, LOOK_GROUND_FS),
        },
        .samplers[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING },
        .texture_sampler_pairs[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 0, .sampler_slot = 0,
                                      .glsl_name = "look_surface" },
        .label = "look plant shader",
    };
    plants.pipeline = sg_make_pipeline(&(sg_pipeline_desc){
        .shader = sg_make_shader(&shader),
        .layout = {
            .buffers = {
                [0].stride = sizeof(FigureVertex),
                [1] = { .stride = sizeof(PlantAt), .step_func = SG_VERTEXSTEP_PER_INSTANCE },
            },
            .attrs = {
                [0] = { .offset = offsetof(FigureVertex, position), .format = SG_VERTEXFORMAT_FLOAT3 },
                [1] = { .offset = offsetof(FigureVertex, normal), .format = SG_VERTEXFORMAT_FLOAT3 },
                [2] = { .offset = offsetof(FigureVertex, colour), .format = SG_VERTEXFORMAT_FLOAT4 },
                [3] = { .buffer_index = 1, .offset = offsetof(PlantAt, place), .format = SG_VERTEXFORMAT_FLOAT4 },
                [4] = { .buffer_index = 1, .offset = offsetof(PlantAt, size), .format = SG_VERTEXFORMAT_FLOAT3 },
            },
        },
        .sample_count = look_samples(),
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "look plant pipeline",
    });
    return sg_query_pipeline_state(plants.pipeline) == SG_RESOURCESTATE_VALID;
}

/* The lowest height of a mesh's boughs, and into `reach` how far they go from its axis, metres. Boughs are what
   is over a metre up and green, or farther out than a small body. */
static float plant_boughs(const FigureVertex *mesh, int first, int count, float *reach)
{
    float lowest = INFINITY;
    *reach = 0;
    for (int i = first; i < first + count; i++) {
        const FigureVertex *v = &mesh[i];
        float out = hypotf(v->position[0], v->position[2]);
        if (v->position[1] > 1 && (v->colour[1] > v->colour[0] || out > 0.5f)) {
            lowest = fminf(lowest, v->position[1]);
            *reach = fmaxf(*reach, out);
        }
    }
    return lowest;
}

static bool plants_load(const char *path)
{
    if (path == nullptr || *path == '\0') {
        return true;
    }
    FILE *file = fopen(path, "rb");
    float head[4] = {};
    if (file == nullptr || fread(head, sizeof head, 1, file) != 1) {
        fprintf(stderr, "look: cannot read the plants at MORK_LOOK_PLANTS\n");
        if (file != nullptr) {
            fclose(file);
        }
        return false;
    }
    size_t vertices = (size_t)head[0], bones = (size_t)head[1], poses = (size_t)head[2], placed = (size_t)head[3];
    size_t bytes = vertices * sizeof(FigureVertex);
    void *mesh = malloc(bytes);
    Figure *of = calloc(placed, sizeof *of);
    bool whole = mesh != nullptr && of != nullptr && fread(mesh, bytes, 1, file) == 1
              && fseek(file, (long)(bones * poses * 12 * sizeof(float)), SEEK_CUR) == 0
              && fread(of, placed * sizeof *of, 1, file) == 1;
    fclose(file);
    plants.columns = calloc((size_t)PLANT_SIDE * PLANT_SIDE, sizeof *plants.columns);
    plants.kept = malloc(PLANTS_MOST * sizeof *plants.kept);
    plants.sorted = malloc(PLANTS_MOST * sizeof *plants.sorted);
    plants.of = malloc(PLANTS_MOST);
    whole = whole && plants.columns != nullptr && plants.kept != nullptr && plants.sorted != nullptr && plants.of != nullptr;
    if (whole) {
        for (size_t i = 0; i < placed; i++) {
            int kind = (int)of[i].x, form = (int)of[i].z;
            if (kind >= 0 && kind < PLANT_KINDS && form >= 0 && form < PLANT_FORMS) {
                plants.meshes[kind][form].first = (int)of[i].first;
                plants.meshes[kind][form].count = (int)of[i].count;
            }
        }
        plants.vertices = sg_make_buffer(&(sg_buffer_desc){ .data = { mesh, bytes }, .label = "look plants" });
        plants.instances = sg_make_buffer(&(sg_buffer_desc){
            .usage = { .vertex_buffer = true, .write_transient = true },
            .size = PLANTS_MOST * sizeof(PlantAt),
            .label = "look plants placed",
        });
        const char *wood = getenv("MORK_LOOK_WOOD");
        plants.study_pines = wood != nullptr && strcmp(wood, "study-pines") == 0;
        bool no_lift = wood != nullptr
            && (strcmp(wood, "first") == 0 || strcmp(wood, "round3") == 0 || strcmp(wood, "round3-hard") == 0);
        for (int kind = 0; kind < PLANT_KINDS; kind++) {
            for (int form = 0; form < PLANT_FORMS; form++) {
                float reach = 0;
                plants.meshes[kind][form].crown =
                    plant_boughs(mesh, plants.meshes[kind][form].first, plants.meshes[kind][form].count, &reach);
                /* The kinds from PineLow to Dead and from Crook to Snag are the trees. */
                bool tree = kind < 5 || (kind >= 9 && kind < 12);
                bool lifts = tree && form == PLANT_FULL && isfinite(plants.meshes[kind][form].crown)
                          && !no_lift && !(plants.study_pines && kind < PLANT_PINES);
                if (lifts) {
                    plants.reach[kind] = 2 * reach;
                }
            }
        }
        plants.feet = getenv("MORK_LOOK_FEET") != nullptr;
        plants.on = true;
    } else {
        fprintf(stderr, "look: the plants' file is short\n");
    }
    free(mesh);
    free(of);
    return whole;
}

/* The column `x`, `z` of chunks as kept, asked for now if its place held another. */
static PlantColumn *plant_column(int x, int z)
{
    PlantColumn *column = &plants.columns[(z & (PLANT_SIDE - 1)) * PLANT_SIDE + (x & (PLANT_SIDE - 1))];
    if (!column->filled || column->x != x || column->z != z) {
        *column = (PlantColumn){ .x = x, .z = z, .filled = true };
        column->count = mork_look_plants(x, z, plants.reach, column->plants);
    }
    return column;
}

/* The frame's instances: every plant within the view, sorted by kind and form. */
static void plants_take(const Camera *camera)
{
    if (!plants.on) {
        return;
    }
    const float edge = MORK_CHUNK_EDGE_METRES;
    int reach = (int)ceilf(plants.radius / edge) + 1;
    int count = 0;
    int of_each[PLANT_KINDS * PLANT_FORMS] = {};
    for (int k = 0; k < 2; k++) {
        int i = k * 2;
        plants.eye[k] = 2 * ((double)camera->eye.chunk[i] * edge + (double)camera->eye.offset[i]);
    }
    for (int dz = -reach; dz <= reach; dz++) {
        for (int dx = -reach; dx <= reach; dx++) {
            float nearest = hypotf(fmaxf((float)abs(dx) - 1, 0), fmaxf((float)abs(dz) - 1, 0)) * edge;
            if (nearest > plants.radius) {
                continue;
            }
            PlantColumn *column = plant_column(camera->eye.chunk[0] + dx, camera->eye.chunk[2] + dz);
            for (uint32_t i = 0; i < column->count && count < PLANTS_MOST; i++) {
                const MorkLookPlant *plant = &column->plants[i];
                const double at[3] = { plant->x / 2, plant->y / 2, plant->z / 2 };
                float from[3];
                for (int k = 0; k < 3; k++) {
                    from[k] = (float)(at[k] - (double)camera->eye.chunk[k] * edge) - camera->eye.offset[k];
                }
                float away = hypotf(from[0], from[2]);
                if (away > plants.radius) {
                    continue;
                }
                column->far[i] = away > (column->far[i] ? FULL_WITHIN : FAR_BEYOND);
                int form = column->far[i] ? PLANT_FAR : PLANT_FULL;
                if (plants.study_pines && plant->kind < PLANT_PINES) {
                    form += PLANT_STUDY;
                }
                float turn = (float)(plant->look >> 6) / 1024 * 6.2831853f;
                float size = 1 - 0.12f * (float)(plant->look & 63) / 63;
                /* One height for both forms, from the full one's boughs, so that the switch does not jump. */
                float lift = plants.reach[plant->kind] > 0
                    ? fmaxf(plant->rise / 2 + CROWN_CLEAR - plants.meshes[plant->kind][PLANT_FULL].crown * size, 0)
                    : 0;
                float crown = plants.meshes[plant->kind][form].crown;
                plants.kept[count] = (PlantAt){ { from[0], from[1], from[2], turn }, size, lift,
                                                lift > 0 ? fmaxf(crown, LIFT_FROM + 1) : 0 };
                plants.of[count] = (uint8_t)(plant->kind * PLANT_FORMS + form);
                of_each[plants.of[count]]++;
                count++;
            }
        }
    }
    int at = 0;
    plants.triangles = plants.draws = 0;
    for (int i = 0; i < PLANT_KINDS * PLANT_FORMS; i++) {
        int kind = i / PLANT_FORMS, form = i % PLANT_FORMS;
        plants.drawn[kind][form].first = at;
        plants.drawn[kind][form].count = 0;
        at += of_each[i];
        plants.triangles += of_each[i] * plants.meshes[kind][form].count / 3;
        plants.draws += of_each[i] > 0;
    }
    for (int i = 0; i < count; i++) {
        int kind = plants.of[i] / PLANT_FORMS, form = plants.of[i] % PLANT_FORMS;
        plants.sorted[plants.drawn[kind][form].first + plants.drawn[kind][form].count++] = plants.kept[i];
    }
    plants.total = count;
    if (count > 0) {
        size_t bytes = (size_t)count * sizeof *plants.sorted;
        sg_write_buffer_transient(&(sg_write_buffer_desc){
            .src.data = { plants.sorted, bytes }, .dst.buffer = plants.instances, .size = bytes,
        });
    }
    if (plants.feet && plants.triangles > plants.most_triangles * 5 / 4) {
        plants.most_triangles = plants.triangles;
        printf("look: plants %d within %.0f m, %d triangles in %d draws\n", count, (double)plants.radius,
               plants.triangles, plants.draws);
        fflush(stdout);
    }
}

static void plants_draw(const float view_proj[16], const SkyUniforms *sky, const Surroundings *around)
{
    if (!plants.on || plants.total == 0) {
        return;
    }
    sg_apply_pipeline(plants.pipeline);
    for (int kind = 0; kind < PLANT_KINDS; kind++) {
        for (int form = 0; form < PLANT_FORMS; form++) {
            if (plants.drawn[kind][form].count == 0) {
                continue;
            }
            sg_apply_bindings(&(sg_bindings){
                .vertex_buffers = { plants.vertices, plants.instances },
                .vertex_buffer_offsets[1] = plants.drawn[kind][form].first * (int)sizeof(PlantAt),
                .views = { look.surface_view, look.ground_view },
                .samplers[0] = look.surface_sampler,
            });
            sg_apply_uniforms(0, &(sg_range){ view_proj, 16 * sizeof(float) });
            sg_apply_uniforms(1, &(sg_range){ sky, sizeof *sky });
            sg_apply_uniforms(2, &(sg_range){ around, sizeof *around });
            sg_apply_uniforms(3, &SG_RANGE(look.uniforms));
            sg_draw(plants.meshes[kind][form].first, plants.meshes[kind][form].count, plants.drawn[kind][form].count);
        }
    }
}

static int plants_by_size(const void *a, const void *b)
{
    float x = *(const float *)a, y = *(const float *)b;
    return (x > y) - (x < y);
}

/* Prints how far the feet of the plants within the view are from the ground as drawn: positive where a foot
   is over it. */
static void plants_feet(void)
{
    if (!plants.on || !plants.feet) {
        return;
    }
    static float drawn[PLANT_SIDE * PLANT_SIDE * 4];
    for (int i = 0; i < PLANT_SIDE * PLANT_SIDE * 4; i++) {
        drawn[i] = NO_FLOOR;
    }
    uint32_t count = 0;
    const FacetFace *faces = facets_faces(&count);
    for (uint32_t f = 0; f < count; f++) {
        const int32_t *low = facets_corner(&faces[f], 0);
        if (faces[f].face == 2) {
            continue;
        }
        float p[4][3];
        bool laid = false;
        for (int cz = (low[2] - 8) >> 4; cz <= (low[2] + 8) >> 4; cz++) {
            for (int cx = (low[0] - 8) >> 4; cx <= (low[0] + 8) >> 4; cx++) {
                int slot = (cz & (PLANT_SIDE - 1)) * PLANT_SIDE + (cx & (PLANT_SIDE - 1));
                const PlantColumn *column = &plants.columns[slot];
                if (!column->filled || column->x != cx || column->z != cz) {
                    continue;
                }
                for (uint32_t i = 0; i < column->count; i++) {
                    float x = (float)column->plants[i].x, z = (float)column->plants[i].z;
                    for (int k = 0; !laid && k < 4; k++) {
                        facets_drawn(&faces[f], k, p[k]);
                    }
                    laid = true;
                    for (int t = 0; t < 2; t++) {
                        const float *a = p[0], *b = p[1 + t], *c = p[2 + t];
                        float whole = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
                        if (fabsf(whole) < 1e-4f) {
                            continue;
                        }
                        float wb = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / whole;
                        float wc = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / whole;
                        if (wb < -1e-3f || wc < -1e-3f || wb + wc > 1.001f) {
                            continue;
                        }
                        float y = a[1] + wb * (b[1] - a[1]) + wc * (c[1] - a[1]);
                        float *held = &drawn[slot * 4 + (int)i];
                        *held = fmaxf(*held, y);
                    }
                }
            }
        }
    }
    static float gaps[PLANT_SIDE * PLANT_SIDE * 4];
    /* Near the eye the ground is drawn whole; farther out it is drawn coarse, which the design lets lie off a foot. */
    static const struct { const char *name; double within; } BANDS[] = { { "within 48 m", 96 }, { "all", 1e9 } };
    for (size_t band = 0; band < sizeof BANDS / sizeof *BANDS; band++) {
        int found = 0, over = 0, under = 0;
        float highest = 0, lowest = 0;
        for (int slot = 0; slot < PLANT_SIDE * PLANT_SIDE; slot++) {
            for (uint32_t i = 0; plants.columns[slot].filled && i < plants.columns[slot].count; i++) {
                const MorkLookPlant *plant = &plants.columns[slot].plants[i];
                if (drawn[slot * 4 + (int)i] <= NO_FLOOR
                    || hypot(plant->x - plants.eye[0], plant->z - plants.eye[1]) > BANDS[band].within) {
                    continue;
                }
                float gap = ((float)plant->y - drawn[slot * 4 + (int)i]) / 2;
                gaps[found++] = fabsf(gap);
                highest = fmaxf(highest, gap);
                lowest = fminf(lowest, gap);
                over += gap > 0.15f;
                under += gap < -0.5f;
            }
        }
        qsort(gaps, (size_t)found, sizeof *gaps, plants_by_size);
        printf("look: feet of %d plants %s against the drawn ground: median %.3f m off, highest %.3f m over "
               "(%d over 0.15), lowest %.3f m under (%d under 0.5)\n",
               found, BANDS[band].name, found > 0 ? (double)gaps[found / 2] : 0.0, (double)highest, over,
               (double)-lowest, under);
    }
    fflush(stdout);
}
